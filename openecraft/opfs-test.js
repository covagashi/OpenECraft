// The worker of the private file system (opfs.js, roadmap 3.30) on a private file system
// in memory, without a browser: `node openecraft/opfs-test.js` (CI job `web`). The files
// keep what a flush made lasting apart from what was written, so that a barrier that
// does not flush a file written before it fails; a write can be made to fail part way.
"use strict";
const fs = require("fs");
const vm = require("vm");

// ---- the private file system in memory; `durable` is what a flush made lasting
let quota = Infinity;
function Dir() { return { kind: "directory", children: new Map() }; }
// The clock of the private file system: a file's lastModified is the time of its last change.
let clock = 1765000000000;
function File() { return { kind: "file", data: new Uint8Array(0), durable: new Uint8Array(0), locked: false, modified: ++clock }; }
function dirHandle(node) {
    return {
        kind: "directory",
        node,
        async getDirectoryHandle(name, opts = {}) {
            let c = node.children.get(name);
            if (!c) { if (!opts.create) throw Object.assign(new Error(name), { name: "NotFoundError" }); c = Dir(); node.children.set(name, c); }
            if (c.kind !== "directory") throw Object.assign(new Error(name), { name: "TypeMismatchError" });
            return dirHandle(c);
        },
        async getFileHandle(name, opts = {}) {
            let c = node.children.get(name);
            if (!c) { if (!opts.create) throw Object.assign(new Error(name), { name: "NotFoundError" }); c = File(); node.children.set(name, c); }
            if (c.kind !== "file") throw Object.assign(new Error(name), { name: "TypeMismatchError" });
            return fileHandle(c, node, name);
        },
        async removeEntry(name) {
            const c = node.children.get(name);
            if (!c) throw Object.assign(new Error(name), { name: "NotFoundError" });
            if (c.locked) throw Object.assign(new Error(name), { name: "NoModificationAllowedError" });
            node.children.delete(name);
        },
        async *entries() { for (const [n, c] of node.children) yield [n, c.kind === "file" ? fileHandle(c, node, n) : dirHandle(c)]; },
    };
}
function fileHandle(file, parentNode, name) {
    return {
        kind: "file",
        async createSyncAccessHandle() {
            if (file.locked) throw Object.assign(new Error(name), { name: "NoModificationAllowedError" });
            file.locked = true;
            return {
                write(bytes, { at }) {
                    let n = bytes.length;
                    if (at + n > quota) n = Math.max(0, quota - at);
                    if (at >= quota) throw Object.assign(new Error("quota"), { name: "QuotaExceededError" });
                    if (n === 0) throw Object.assign(new Error("quota"), { name: "QuotaExceededError" });
                    const size = Math.max(file.data.length, at + n);
                    const next = new Uint8Array(size);
                    next.set(file.data);
                    next.set(bytes.subarray(0, n), at);
                    file.data = next;
                    file.modified = ++clock;
                    return n;
                },
                getSize() { return file.data.length; },
                truncate(n) { const next = new Uint8Array(n); next.set(file.data.subarray(0, n)); file.data = next; file.modified = ++clock; },
                flush() { file.durable = file.data.slice(); },
                close() { file.locked = false; },
            };
        },
        async getFile() { if (file.locked) throw Object.assign(new Error(name), { name: "NoModificationAllowedError" }); return { arrayBuffer: async () => file.data.slice().buffer, lastModified: file.modified }; },
        async move(toDir, toName) {
            if (file.locked) throw Object.assign(new Error(name), { name: "NoModificationAllowedError" });
            parentNode.children.delete(name);
            toDir.node.children.set(toName, file);
        },
    };
}
const root = Dir();

// ---- the Web Locks of the origin, shared by the workers of its tabs; a worker that
// ended gives its locks back
const lockQueues = new Map(); // name → the requests waiting; held while it is here
function locksOf(worker) {
    return {
        request(name, options, callback) {
            if (typeof options === "function") { callback = options; options = {}; }
            const release = () => {
                const waiting = lockQueues.get(name);
                const next = waiting && waiting.shift();
                if (next) next(); else lockQueues.delete(name);
            };
            const run = () => {
                if (worker.ended) { release(); return new Promise(() => {}); }
                let result;
                try { result = Promise.resolve(callback({ name })); } catch (error) { result = Promise.reject(error); }
                worker.held.add(release);
                const done = () => { if (worker.held.delete(release)) release(); };
                return result.then(v => { done(); return v; }, e => { done(); throw e; });
            };
            if (!lockQueues.has(name)) { lockQueues.set(name, []); return run(); }
            if (options.ifAvailable) return Promise.resolve(callback(null));
            return new Promise((resolve, reject) => {
                const grant = () => resolve(run());
                lockQueues.get(name).push(grant);
                if (options.signal) options.signal.addEventListener("abort", () => {
                    const waiting = lockQueues.get(name);
                    const at = waiting ? waiting.indexOf(grant) : -1;
                    if (at < 0) return;
                    waiting.splice(at, 1);
                    reject(Object.assign(new Error("aborted"), { name: "AbortError" }));
                });
            });
        },
    };
}

// ---- a worker in a context of its own, as each tab starts one
const script = fs.readFileSync(process.argv[2] || require("path").join(__dirname, "opfs.js"), "utf8");
function startWorker() {
    const worker = { answers: [], ended: false, held: new Set() };
    const ctx = { onmessage: null, navigator: { storage: { getDirectory: async () => dirHandle(root) }, locks: locksOf(worker) }, postMessage: m => { if (!worker.ended) worker.answers.push(m); }, TextDecoder, TextEncoder, Uint8Array, DataView, ArrayBuffer, BigInt, Promise, Error, Map, Set, Object, String, Number, AbortSignal, console };
    // The end of the worker (WorkerGlobalScope.close): its locks are given back.
    ctx.close = () => { worker.ended = true; for (const release of [...worker.held]) { worker.held.delete(release); release(); } };
    ctx.self = ctx;
    vm.createContext(ctx);
    vm.runInContext(script, ctx);
    worker.ctx = ctx;
    worker.send = data => ctx.onmessage({ data });
    return worker;
}
const first = startWorker();
const answers = first.answers;
const send = first.send;
const idle = async (n = 50) => { for (let i = 0; i < n; i++) await new Promise(r => setImmediate(r)); };

// ---- batches as Batch::encode makes them: version 2 with an append (tag 7), else 1
function batch(mirror, first, changes, version = changes.some(c => c[0] === 7) ? 2 : 1) {
    const enc = new TextEncoder();
    const parts = [];
    const u32 = n => { const b = new Uint8Array(4); new DataView(b.buffer).setUint32(0, n, true); parts.push(b); };
    const u64 = n => { const b = new Uint8Array(8); new DataView(b.buffer).setBigUint64(0, BigInt(n), true); parts.push(b); };
    const path = p => { const b = enc.encode(p); u32(b.length); parts.push(b); };
    parts.push(new Uint8Array([0x4f, 0x45, 0x43, 0x4d, version]));
    u64(mirror); u64(first); u32(changes.length);
    for (const c of changes) {
        const [tag, ...args] = c;
        parts.push(new Uint8Array([tag]));
        if (tag === 1 || tag === 7) { path(args[0]); const b = typeof args[1] === "string" ? enc.encode(args[1]) : args[1]; u64(b.length); parts.push(b); }
        else if (tag === 2) { path(args[0]); path(args[1]); }
        else path(args[0]);
    }
    const size = parts.reduce((n, p) => n + p.length, 0);
    const out = new Uint8Array(size);
    let at = 0;
    for (const p of parts) { out.set(p, at); at += p.length; }
    return out.buffer;
}
// A snapshot as decode_snapshot (mirror.rs) reads it: folders (tag 5), files (tag 1) and
// files with their time (tag 8, version 3 only).
function decodeSnapshot(buffer) {
    const bytes = new Uint8Array(buffer);
    const view = new DataView(buffer);
    let at = 0;
    const u32 = () => { at += 4; return view.getUint32(at - 4, true); };
    const u64 = () => { at += 8; return view.getBigUint64(at - 8, true); };
    const path = () => { const n = u32(); at += n; return new TextDecoder().decode(bytes.subarray(at - n, at)); };
    const content = () => { const n = Number(u64()); at += n; return bytes.subarray(at - n, at); };
    at = 4;
    const out = { version: bytes[at++], mirror: u64(), first: u64(), entries: [] };
    const count = u32();
    for (let i = 0; i < count; i++) {
        const tag = bytes[at++];
        if (tag === 5) out.entries.push({ tag, path: path() });
        else if (tag === 1) out.entries.push({ tag, path: path(), content: content() });
        else if (tag === 8 && out.version === 3) { const p = path(); const time = u64(); out.entries.push({ tag, path: p, time, content: content() }); }
        else throw new Error(`unknown entry ${tag}`);
    }
    if (at !== bytes.length) throw new Error("data after the last entry");
    return out;
}
const node = p => p.slice(1).split("/").reduce((n, name) => n.children.get(name), root);
const text = b => new TextDecoder().decode(b);

let failures = 0;
function check(what, ok, detail) { console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok ? "" : ": " + detail}`); if (!ok) failures++; }

(async () => {
    const M = (1n << 62n) + 5n;
    // Case 1: one batch, a rename between the write and its barrier.
    send({ batch: batch(M, 1, [[5, "/p"], [5, "/p/journal"], [1, "/p/journal/x.jsonl", "line 1\n"], [1, "/p/page.json.tmp", "{}"], [2, "/p/page.json.tmp", "/p/page.json"], [6, "/p/journal/x.jsonl"]]) });
    await idle();
    check("one batch: done", answers.at(-1).done === 6n, JSON.stringify(answers.at(-1), (k, v) => typeof v === "bigint" ? String(v) : v));
    check("one batch: the barrier flushed the journal closed by the rename", text(node("/p/journal/x.jsonl").durable) === "line 1\n", JSON.stringify(text(node("/p/journal/x.jsonl").durable)));
    // Case 2: the append in one batch, its flush in the next.
    send({ batch: batch(M, 7, [[1, "/p/journal/x.jsonl", "line 1\nline 2\n"]]) });
    send({ batch: batch(M, 8, [[6, "/p/journal/x.jsonl"]]) });
    await idle();
    check("two batches: done", answers.at(-1).done === 8n, String(answers.at(-1).done));
    check("two batches: the barrier flushed the journal of the batch before", text(node("/p/journal/x.jsonl").durable) === "line 1\nline 2\n", JSON.stringify(text(node("/p/journal/x.jsonl").durable)));
    // A write that fails part way keeps the lines the file had.
    const before = "line 1\nline 2\n";
    quota = 5;
    send({ batch: batch(M, 9, [[1, "/p/journal/x.jsonl", before + "line 3 is long\n"]]) });
    await idle();
    quota = Infinity;
    check("quota: the change fails", answers.at(-1).failed === 9n, JSON.stringify(answers.at(-1), (k, v) => typeof v === "bigint" ? String(v) : v));
    check("quota: the file keeps its lines", text(node("/p/journal/x.jsonl").data).startsWith(before), JSON.stringify(text(node("/p/journal/x.jsonl").data)));
    // Loads of a mirror whose id changed with a load: as of the changes handed out.
    const N = (1n << 62n) + 6n;
    send({ batch: batch(N, 1, [[5, "/q"]]) });
    send({ mirror: N, load: "/q", handed: 1n });
    await idle();
    check("first load as of 1", answers.at(-1).as_of === 1n, String(answers.at(-1).as_of));
    const N2 = N + 10n; // the id the mirror took with the load
    send({ mirror: N2, load: "/q", handed: 1n });
    await idle();
    check("second load under the new id as of 1", answers.at(-1).as_of === 1n, String(answers.at(-1).as_of));
    send({ mirror: M, load: "/p", handed: 9n });
    await idle();
    check("a load of a failed mirror is as of its last change made", answers.at(-1).as_of === 8n, String(answers.at(-1).as_of));

    // Two tabs: a load of the second waits for the batch the first is making, so that it
    // neither reads a file the batch holds open nor half of the batch.
    const tabA = startWorker();
    const tabB = startWorker();
    const A = (1n << 62n) + 20n;
    tabA.send({ batch: batch(A, 1, [[5, "/r"], [5, "/r/journal"], [1, "/r/journal/x.jsonl", "old\n"], [1, "/r/page.json", "page 1"]]) });
    await idle();
    tabA.send({ batch: batch(A, 5, [[1, "/r/journal/x.jsonl", "old\nnew\n"], [1, "/r/page.json", "page 2"], [6, "/r/journal/x.jsonl"]]) });
    tabB.send({ mirror: A + 1n, load: "/r", handed: 0n });
    await idle(200);
    const loaded = tabB.answers.at(-1) || {};
    const snapshot = loaded.snapshot ? text(new Uint8Array(loaded.snapshot)) : "";
    check("two tabs: the load is answered with a snapshot", !!loaded.snapshot, JSON.stringify(loaded.error));
    check("two tabs: the snapshot holds all of the batch", snapshot.includes("old\nnew\n") && snapshot.includes("page 2") && !snapshot.includes("page 1"), JSON.stringify(snapshot));

    // Locks: the same folder locked twice in one tab is held until both gave it back.
    tabA.send({ lock: "/r" });
    tabA.send({ lock: "/r" });
    tabA.send({ unlock: "/r" });
    await idle();
    tabB.send({ lock: "/r" });
    await idle();
    check("two locks of one tab: both held", tabA.answers.filter(a => a.lock === "/r").length === 2 && tabA.answers.filter(a => a.lock === "/r").every(a => a.held === true), JSON.stringify(tabA.answers.filter(a => a.lock)));
    check("two locks of one tab: one unlock keeps it from the other tab", tabB.answers.filter(a => a.lock === "/r").length === 0, JSON.stringify(tabB.answers.filter(a => a.lock)));
    // A tab that opens a folder while the tab before it (a reload) is still ending waits
    // for its lock instead of opening the folder read-only.
    tabA.send({ end: true });
    await idle(200);
    const answerB = tabB.answers.filter(a => a.lock === "/r");
    check("two locks of one tab: the other tab waited, then got it when the first tab ended", answerB.length === 1 && answerB[0].held === true, JSON.stringify(answerB));
    check("the end of a worker ends it", tabA.ended, "not ended");

    // The end of a worker makes the batches sent before it.
    const tabC = startWorker();
    const C = (1n << 62n) + 30n;
    tabC.send({ batch: batch(C, 1, [[5, "/s"], [1, "/s/a", "a"], [6, "/s/a"]]) });
    tabC.send({ end: true });
    await idle(200);
    check("end: the batch before it is made", node("/s/a") && text(node("/s/a").durable) === "a", "not made");

    // Appends (version 2): only the bytes added, after the end of the file, also of a file
    // written or appended to before in the batch; the barrier flushes them.
    const tabD = startWorker();
    const D = (1n << 62n) + 40n;
    const show = a => JSON.stringify(a, (k, v) => typeof v === "bigint" ? String(v) : v);
    tabD.send({ batch: batch(D, 1, [[5, "/t"], [1, "/t/j.jsonl", "line 1\n"]]) });
    await idle();
    tabD.send({ batch: batch(D, 3, [[7, "/t/j.jsonl", "line 2\n"], [7, "/t/j.jsonl", "line 3\n"], [7, "/t/new.jsonl", "first\n"], [1, "/t/k", "x"], [7, "/t/k", "y"], [6, "/t"]]) });
    await idle();
    check("append: done", tabD.answers.at(-1).done === 8n, show(tabD.answers.at(-1)));
    check("append: the lines added after the file's", text(node("/t/j.jsonl").durable) === "line 1\nline 2\nline 3\n", JSON.stringify(text(node("/t/j.jsonl").data)));
    check("append: a missing file is made", text(node("/t/new.jsonl").durable) === "first\n", JSON.stringify(text(node("/t/new.jsonl").data)));
    check("append: after a write of the batch", text(node("/t/k").durable) === "xy", JSON.stringify(text(node("/t/k").data)));
    // An append that fails part way is cut back: the file keeps whole lines.
    quota = node("/t/j.jsonl").data.length + 3;
    tabD.send({ batch: batch(D, 9, [[7, "/t/j.jsonl", "line 4 is long\n"]]) });
    await idle();
    quota = Infinity;
    check("append: the quota fails it", tabD.answers.at(-1).failed === 9n, show(tabD.answers.at(-1)));
    check("append: cut back to the lines before", text(node("/t/j.jsonl").data) === "line 1\nline 2\nline 3\n", JSON.stringify(text(node("/t/j.jsonl").data)));
    // Version 1 has no append; a version after 2 is not taken.
    const E = (1n << 62n) + 50n;
    tabD.send({ batch: batch(E, 1, [[5, "/u"], [7, "/u/a", "a"]], 1) });
    await idle();
    check("append: refused in a batch of version 1", tabD.answers.at(-1).failed === 1n && !node("/u"), show(tabD.answers.at(-1)));
    const F = (1n << 62n) + 60n;
    tabD.send({ batch: batch(F, 1, [[5, "/v"]], 3) });
    await idle();
    check("a batch of version 3 is refused before its head is read", /no batch of this version/.test(tabD.answers.at(-1).error) && !node("/v"), show(tabD.answers.at(-1)));
    const G = (1n << 62n) + 70n;
    tabD.send({ batch: batch(G, 1, [[5, "/w"], [1, "/w/a", "a"]], 2) });
    await idle();
    check("a batch of version 2 without an append is taken", tabD.answers.at(-1).done === 2n && text(node("/w/a").data) === "a", show(tabD.answers.at(-1)));

    // The snapshot of a load (version 3) gives each file its lastModified (tag 8: path,
    // time, content); a file whose time the browser does not give goes without (tag 1).
    const H = (1n << 62n) + 80n;
    tabD.send({ batch: batch(H, 1, [[5, "/x"], [5, "/x/pages"], [1, "/x/a", "one"], [1, "/x/pages/b", "two"], [1, "/x/c", "three"]]) });
    await idle();
    check("times: the batch is made", tabD.answers.at(-1).done === 5n, show(tabD.answers.at(-1)));
    node("/x/c").modified = undefined;
    tabD.send({ mirror: H, load: "/x", handed: 5n });
    await idle();
    const timed = decodeSnapshot(tabD.answers.at(-1).snapshot);
    check("times: a snapshot of version 3, numbered from 1", timed.version === 3 && timed.mirror === H && timed.first === 1n, show(timed));
    const byPath = new Map(timed.entries.map(e => [e.path, e]));
    check("times: the folders without a time", byPath.get("/x").tag === 5 && byPath.get("/x/pages").tag === 5, show(timed.entries));
    check("times: each file with its lastModified", byPath.get("/x/a").tag === 8 && byPath.get("/x/a").time === BigInt(node("/x/a").modified) && text(byPath.get("/x/a").content) === "one" && byPath.get("/x/pages/b").time === BigInt(node("/x/pages/b").modified), show(timed.entries));
    check("times: a file without a time goes as in version 1", byPath.get("/x/c").tag === 1 && text(byPath.get("/x/c").content) === "three", show(byPath.get("/x/c")));
    // A file written again has a later time in the next snapshot.
    const dated = node("/x/a").modified;
    tabD.send({ batch: batch(H, 6, [[1, "/x/a", "uno"]]) });
    tabD.send({ mirror: H, load: "/x", handed: 6n });
    await idle();
    const again = new Map(decodeSnapshot(tabD.answers.at(-1).snapshot).entries.map(e => [e.path, e]));
    check("times: a file written again is dated later", again.get("/x/a").time > BigInt(dated) && again.get("/x/pages/b").time === byPath.get("/x/pages/b").time, show([...again.values()]));
    console.log(failures ? `${failures} failed` : "all passed");
    process.exit(failures ? 1 : 0);
})();
