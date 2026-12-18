// The worker of the browser's private file system (roadmap 3.30,
// docs/roadmap/plans/3-30-opfs.md): the page keeps the files of the open project folders
// in memory (openecraft_base::fsys::mirror::MirrorFs) and hands their changes here in
// batches (openecraft_ui::io::OpfsWorker); only a dedicated worker can write the private
// file system synchronously. The changes of a batch are made in order, each as
// mirror::apply makes it, and answered with the number of the last one, or of the one
// that could not be made: after that nothing more of that mirror is made, so the disk
// keeps a prefix of its log. A folder is read back as a snapshot (a batch that creates its
// folders and writes its files) as of the last change the page handed out before it. A Web
// Lock named after a project folder keeps a second tab from writing it.
// Batches of version 1 and 2 (2 adds the append of the bytes added to a file); snapshots
// of version 3 (the change time of each file) for a page that asks for them (`timed`),
// else of version 1. The time of a file is the later of File.lastModified and the time
// this worker recorded before it last wrote or moved the file (TIMES): whether a browser
// moves lastModified with every write of an access handle is not relied on.
// Messages: {batch: ArrayBuffer} → {mirror, done} | {mirror, failed, message};
// {mirror, load: path, handed, timed} → {mirror, load, as_of, snapshot: ArrayBuffer} | {mirror, load, error};
// {lock: path} → {lock, held}; {unlock: path} → {lock, held}; {end: true}. {error}: the worker
// stopped, it makes no batch and reads no folder any more. Mirrors and numbers are BigInts.
"use strict";

const MAGIC = [0x4f, 0x45, 0x43, 0x4d]; // "OECM"
// Version 2 adds the append (tag 7); a batch without one comes as version 1.
const VERSION = 2;
const PLAIN = 1;
// The version of a snapshot with the change times of its files (tag 8); never a batch.
const TIMED = 3;
const utf8 = new TextDecoder("utf-8", { fatal: true });

// Changes not made: the mirrors whose batch failed.
const failed = new Set();
// The last change made of each mirror whose batch failed.
const done = new Map();
// The files written in this batch, open: path → FileSystemSyncAccessHandle.
const open = new Map();
// The locks held: path → its release.
const locks = new Map();
// The record of the times of the workers' writes at the root of the private file system, a
// line [path, time] for each file written and each entry moved, appended before the batch
// changes them: a file (or what is below a folder) is changed at that time or later. No
// load holds it. A load folds it to a line per path once it grew.
const TIMES = ".openecraft-times";
const FOLD = 1000;
// The record folded, before it is moved over TIMES; a fold cut short leaves it, unread.
const FOLDING = ".openecraft-times.folding";
// The latest time recorded or read here; a new one is after it, also when the clock goes back.
let latest = null;
// The size of the record as this worker read or left it last: of another size, another worker
// recorded or folded since.
let known = null;
// Why the worker stopped: a batch was lost without a mirror to fail, so that no later one may
// be made (the disk would miss a change before it).
let stopped = null;

// Ends the work of the worker: the page fails its mirror with the error.
function stop(error) {
    stopped ??= describe(error);
    postMessage({ error: stopped });
}

function describe(error) {
    return error && error.name ? `${error.name}: ${error.message}` : String(error);
}

// The batch of Batch::encode (mirror.rs): the head, then the changes, little endian.
function decode(buffer) {
    const bytes = new Uint8Array(buffer);
    const view = new DataView(buffer);
    let at = 0;
    const take = n => {
        if (n > bytes.length - at) throw new Error("batch cut short");
        at += n;
        return at - n;
    };
    const u32 = () => view.getUint32(take(4), true);
    const u64 = () => view.getBigUint64(take(8), true);
    const path = () => {
        const n = u32();
        const start = take(n);
        return utf8.decode(bytes.subarray(start, start + n));
    };
    const content = () => {
        const n = u64();
        if (n > BigInt(bytes.length - at)) throw new Error("batch cut short");
        const start = take(Number(n));
        return bytes.subarray(start, at);
    };
    const head = { mirror: null, first: null, changes: [] };
    const version = MAGIC.some(b => bytes[take(1)] !== b) ? 0 : bytes[take(1)];
    if (version < PLAIN || version > VERSION) throw Object.assign(new Error("no batch of this version"), { head });
    head.mirror = u64();
    head.first = u64();
    try {
        const count = u32();
        if (head.first === 0n) throw new Error("no change has this number");
        for (let i = 0; i < count; i++) {
            const tag = bytes[take(1)];
            switch (tag) {
                case 1: head.changes.push({ write: path(), bytes: content() }); break;
                case 2: head.changes.push({ rename: path(), to: path() }); break;
                case 3: head.changes.push({ removeFile: path() }); break;
                case 4: head.changes.push({ removeDir: path() }); break;
                case 5: head.changes.push({ createDir: path() }); break;
                case 6: head.changes.push({ flush: path() }); break;
                case 7: if (version < 2) throw new Error(`unknown change ${tag}`); head.changes.push({ append: path(), bytes: content() }); break;
                default: throw new Error(`unknown change ${tag}`);
            }
        }
        if (at !== bytes.length) throw new Error("data after the last change");
    } catch (error) {
        throw Object.assign(error, { head });
    }
    return head;
}

// A snapshot as encode_timed_snapshot (mirror.rs) makes it (version 3): a batch numbered
// from 1 that creates each folder (tag 5) and writes each file with its change time in
// whole milliseconds (tag 8: path, time, content), or without one (tag 1) when the file
// gave none. Without `timed` it is of version 1, without times, as a page of a build before
// them reads it.
function encodeSnapshot(mirror, entries, timed) {
    const encoder = new TextEncoder();
    const parts = entries.map(([path, content, modified]) => [encoder.encode(path), content, timed && content && Number.isFinite(modified) && modified >= 0 ? BigInt(Math.floor(modified)) : null]);
    const size = 25 + parts.reduce((n, [path, content, time]) => n + 5 + path.length + (content ? 8 + content.length : 0) + (time !== null ? 8 : 0), 0);
    const buffer = new ArrayBuffer(size);
    const bytes = new Uint8Array(buffer);
    const view = new DataView(buffer);
    bytes.set(MAGIC, 0);
    bytes[4] = timed ? TIMED : PLAIN;
    view.setBigUint64(5, mirror, true);
    view.setBigUint64(13, 1n, true);
    view.setUint32(21, parts.length, true);
    let at = 25;
    for (const [path, content, time] of parts) {
        bytes[at] = !content ? 5 : time !== null ? 8 : 1;
        view.setUint32(at + 1, path.length, true);
        bytes.set(path, at + 5);
        at += 5 + path.length;
        if (time !== null) {
            view.setBigUint64(at, time, true);
            at += 8;
        }
        if (content) {
            view.setBigUint64(at, BigInt(content.length), true);
            bytes.set(content, at + 8);
            at += 8 + content.length;
        }
    }
    return buffer;
}

// The names of a path as mirror::wire spells it ("/" and the names joined by "/").
function names(path) {
    return path === "/" ? [] : path.slice(1).split("/");
}

async function folder(list, create) {
    let dir = await navigator.storage.getDirectory();
    for (const name of list) dir = await dir.getDirectoryHandle(name, { create });
    return dir;
}

// The folder a path is in, which exists, and its name there.
async function parent(path) {
    const list = names(path);
    const name = list.pop();
    if (name === undefined) throw new Error("the root has no folder");
    return [await folder(list, false), name];
}

async function entry(dir, name) {
    try {
        return await dir.getFileHandle(name);
    } catch (error) {
        if (error.name !== "TypeMismatchError") throw error;
        return await dir.getDirectoryHandle(name);
    }
}

// The times recorded (path → the latest time of its lines) and the number of lines read.
async function readTimes() {
    let file;
    try {
        file = await (await (await navigator.storage.getDirectory()).getFileHandle(TIMES)).getFile();
    } catch (error) {
        if (error.name === "NotFoundError") return { times: new Map(), lines: 0 };
        throw error;
    }
    return parseTimes(new Uint8Array(await file.arrayBuffer()));
}

// The times of the record `bytes`, all of it.
function parseTimes(bytes) {
    const times = new Map();
    let lines = 0;
    known = bytes.length;
    for (const line of new TextDecoder().decode(bytes).split("\n")) {
        let record;
        try {
            record = JSON.parse(line);
        } catch (_) {
            // The end of the record, or a line cut short when the page was killed.
            continue;
        }
        const [path, time] = Array.isArray(record) ? record : [];
        if (typeof path !== "string" || !Number.isFinite(time)) continue;
        lines++;
        if (!(times.get(path) >= time)) times.set(path, time);
        if (latest === null || time > latest) latest = time;
    }
    return { times, lines };
}

// Records the paths as changed now, before a batch changes them: after every time recorded
// or read here before, also by the worker of another tab meanwhile.
async function record(paths) {
    const handle = await (await (await navigator.storage.getDirectory()).getFileHandle(TIMES, { create: true })).createSyncAccessHandle();
    try {
        const size = handle.getSize();
        if (size !== known) {
            const bytes = new Uint8Array(size);
            for (let at = 0; at < size;) {
                const n = handle.read(bytes.subarray(at), { at });
                if (n <= 0) throw new Error("the record of the times cannot be read");
                at += n;
            }
            parseTimes(bytes);
        }
        const time = Math.max(Date.now(), latest === null ? 0 : latest + 1);
        latest = time;
        // A line cut short before is ended, so that it does not swallow the first one here.
        const last = new Uint8Array(1);
        const lead = size > 0 && handle.read(last, { at: size - 1 }) === 1 && last[0] !== 10 ? "\n" : "";
        try {
            const lines = new TextEncoder().encode(lead + paths.map(path => JSON.stringify([path, time]) + "\n").join(""));
            writeAll(handle, lines, size);
            handle.flush();
            known = size + lines.length;
        } catch (error) {
            known = null;
            try {
                handle.truncate(size);
            } catch (_) {
                // The failure of the record is the one reported.
            }
            throw error;
        }
    } finally {
        handle.close();
    }
}

// The time of the file at path: the later of its lastModified and the times recorded for it
// and for the folders it is in (moved); none when neither is known.
function timeOf(times, path, modified) {
    let time = Number.isFinite(modified) ? modified : null;
    for (let at = path; ; at = at.slice(0, at.lastIndexOf("/")) || "/") {
        const recorded = times.get(at);
        if (recorded !== undefined && (time === null || recorded > time)) time = recorded;
        if (at === "/") return time;
    }
}

async function exists(path) {
    if (path === "/") return true;
    try {
        const [dir, name] = await parent(path);
        await entry(dir, name);
        return true;
    } catch (error) {
        return error.name !== "NotFoundError";
    }
}

// Writes the record again with a line per path that exists, once it holds many more lines:
// into FOLDING, flushed, then moved over the record in one step. Never in place, where a
// write cut short could leave the folded line of a path over its old ones, neither readable.
async function foldTimes(times, lines) {
    if (lines <= 2 * times.size + FOLD) return;
    const kept = [];
    for (const [path, time] of times) if (await exists(path)) kept.push(JSON.stringify([path, time]) + "\n");
    const bytes = new TextEncoder().encode(kept.join(""));
    const root = await navigator.storage.getDirectory();
    const file = await root.getFileHandle(FOLDING, { create: true });
    if (typeof file.move !== "function") return;
    const handle = await file.createSyncAccessHandle();
    try {
        writeAll(handle, bytes, 0);
        handle.truncate(bytes.length);
        handle.flush();
    } finally {
        handle.close();
    }
    await file.move(root, TIMES);
    known = bytes.length;
}

// Flushes and closes the files written. A file open for writing is locked, so it is
// closed before a move, a removal, a load and at the end of a batch; it is flushed every
// time it is closed (close does not flush), so that a barrier finds every file written
// before it flushed, also one closed before the barrier came.
function closeFiles() {
    const handles = [...open.values()];
    open.clear();
    let failure = null;
    for (const handle of handles) {
        try {
            handle.flush();
        } catch (error) {
            failure ||= error;
        }
        handle.close();
    }
    if (failure) throw failure;
}

// The file at path open for writing (made if missing), kept open for the rest of the batch.
async function writable(path) {
    let handle = open.get(path);
    if (!handle) {
        const [dir, name] = await parent(path);
        handle = await (await dir.getFileHandle(name, { create: true })).createSyncAccessHandle();
        open.set(path, handle);
    }
    return handle;
}

// Writes all of bytes into the open file from offset at.
function writeAll(handle, bytes, at) {
    for (let done = 0; done < bytes.length;) {
        const n = handle.write(bytes.subarray(done), { at: at + done });
        if (n <= 0) throw new Error("nothing written");
        done += n;
    }
}

async function make(change) {
    if (change.write !== undefined) {
        const handle = await writable(change.write);
        // The new content over the old one, cut to its length after: a write that fails
        // part way (the quota is used up) leaves a file that only grows with its old
        // content, as a journal segment does, instead of an empty one.
        writeAll(handle, change.bytes, 0);
        handle.truncate(change.bytes.length);
    } else if (change.append !== undefined) {
        // Only the bytes added (a line of the journal), after the end of the file; an
        // append that fails part way is cut back, so the file keeps whole lines.
        const handle = await writable(change.append);
        const size = handle.getSize();
        try {
            writeAll(handle, change.bytes, size);
        } catch (error) {
            try {
                handle.truncate(size);
            } catch (_) {
                // The failure of the append is the one reported.
            }
            throw error;
        }
    } else if (change.rename !== undefined) {
        closeFiles();
        const [from, fromName] = await parent(change.rename);
        const [to, toName] = await parent(change.to);
        const handle = await entry(from, fromName);
        // A move replaces the file at the target in one step, as an atomic save needs; a
        // copy and a removal would leave it torn if the page is killed in between.
        if (typeof handle.move !== "function") throw new Error("this browser cannot move entries of its private file system");
        await handle.move(to, toName);
    } else if (change.removeFile !== undefined || change.removeDir !== undefined) {
        closeFiles();
        const [dir, name] = await parent(change.removeFile ?? change.removeDir);
        await dir.removeEntry(name);
    } else if (change.createDir !== undefined) {
        await folder(names(change.createDir), true);
    } else if (change.flush !== undefined) {
        closeFiles();
    }
}

async function run(buffer) {
    if (stopped !== null) return;
    let batch;
    try {
        batch = decode(buffer);
    } catch (error) {
        const { mirror, first } = error.head || {};
        if (mirror === null || mirror === undefined) {
            stop(error);
        } else if (!failed.has(mirror)) {
            failed.add(mirror);
            done.set(mirror, (first || 1n) - 1n);
            postMessage({ mirror, failed: first || 1n, message: describe(error) });
        }
        return;
    }
    const mirror = batch.mirror;
    if (failed.has(mirror)) return;
    const last = batch.first - 1n + BigInt(batch.changes.length);
    let number = batch.first;
    try {
        const dated = new Set();
        for (const change of batch.changes) {
            const path = change.write ?? change.append ?? change.to;
            if (path !== undefined) dated.add(path);
        }
        if (dated.size) await record([...dated]);
        for (const change of batch.changes) {
            await make(change);
            number++;
        }
        closeFiles();
    } catch (error) {
        try {
            closeFiles();
        } catch (_) {
            // The first failure is the one reported.
        }
        // A flush that fails at the end of the batch counts against its last change.
        if (number > last) number = last;
        failed.add(mirror);
        done.set(mirror, number - 1n);
        postMessage({ mirror, failed: number, message: describe(error) });
        return;
    }
    postMessage({ mirror, done: last });
}

// The folder at path (made if missing) and what is below it, each folder before its
// content, as of the last change the page handed out before it asked (`handed`): the
// messages are handled in the order they were sent, so every batch sent before is made,
// unless one of this mirror failed. The page sends `handed` since a load gives its mirror
// a new id, under which the worker has made nothing yet.
async function load(mirror, path, handed, timed) {
    const as_of = failed.has(mirror) ? done.get(mirror) || 0n : typeof handed === "bigint" ? handed : 0n;
    try {
        // A snapshot without the batch lost would pass for one with it.
        if (stopped !== null) throw new Error(stopped);
        closeFiles();
        const { times, lines } = timed ? await readTimes() : { times: new Map(), lines: 0 };
        const entries = [[path, null]];
        const walk = async (dir, at) => {
            const found = [];
            for await (const [name, handle] of dir.entries()) found.push([name, handle]);
            found.sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
            for (const [name, handle] of found) {
                if (at === "/" && (name === TIMES || name === FOLDING)) continue;
                const below = at === "/" ? "/" + name : at + "/" + name;
                if (handle.kind === "directory") {
                    entries.push([below, null]);
                    await walk(handle, below);
                } else {
                    const file = await handle.getFile();
                    const time = timeOf(times, below, file.lastModified);
                    // The page dates its writes after the times it loaded; the times recorded
                    // here go after them too.
                    if (time !== null && (latest === null || time > latest)) latest = time;
                    entries.push([below, new Uint8Array(await file.arrayBuffer()), time]);
                }
            }
        };
        await walk(await folder(names(path), true), path);
        const snapshot = encodeSnapshot(mirror, entries, timed);
        postMessage({ mirror, load: path, as_of, snapshot }, [snapshot]);
        // After the answer: the start of the editor does not wait for it.
        try {
            await foldTimes(times, lines);
        } catch (_) {
            // The record stays as it was; the load does not depend on it.
        }
    } catch (error) {
        postMessage({ mirror, load: path, error: describe(error) });
    }
}

// How long a lock held by another tab is waited for: a tab reloaded or opened again
// finds the worker of the page before it still ending.
const LOCK_WAIT = 2000;

// Answers whether the lock of the folder is held here; it stays until as many unlocks
// as locks (or the end of the worker, with its page).
async function lock(path) {
    const mine = locks.get(path);
    if (mine) {
        mine.count++;
        postMessage({ lock: path, held: true });
        return;
    }
    if (!navigator.locks) {
        postMessage({ lock: path, held: false });
        return;
    }
    const wait = typeof AbortSignal !== "undefined" && AbortSignal.timeout ? { signal: AbortSignal.timeout(LOCK_WAIT) } : { ifAvailable: true };
    await new Promise(answered => {
        navigator.locks.request("openecraft-opfs:" + path, wait, held => {
            postMessage({ lock: path, held: !!held });
            answered();
            if (held) return new Promise(release => locks.set(path, { release, count: 1 }));
        }).catch(() => {
            postMessage({ lock: path, held: false });
            answered();
        });
    });
}

// Answers whether the folder is still held here (locked more often than unlocked).
function unlock(path) {
    const mine = locks.get(path);
    if (mine && --mine.count === 0) {
        locks.delete(path);
        mine.release();
    }
    postMessage({ lock: path, held: locks.has(path) });
}

// The batches and loads of every tab of the origin one after the other: a load of another
// tab reads no folder in the middle of a batch, nor a file a batch holds open.
function exclusive(work) {
    return navigator.locks ? navigator.locks.request("openecraft-opfs-io", work) : work();
}

async function handle(message) {
    if (message.batch) await exclusive(() => run(message.batch));
    else if (message.load !== undefined) await exclusive(() => load(message.mirror, message.load, message.handed, message.timed === true));
    else if (message.lock !== undefined) await lock(message.lock);
    else if (message.unlock !== undefined) unlock(message.unlock);
    // The page is done with the worker: it ends after the messages before, with its locks.
    else if (message.end) self.close();
}

// One message after the other: a load reads what the batches before it made.
let queue = Promise.resolve();
onmessage = event => {
    queue = queue.then(() => handle(event.data)).catch(stop);
};
