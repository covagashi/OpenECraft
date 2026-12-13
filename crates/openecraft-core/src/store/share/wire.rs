//! The connection of a guest to the host of a project folder on a network share (ADR 0008),
//! and of a program to the host of a folder on its own computer ([`super::super::local`]):
//! authenticated both ways by the key of the host's session file and sealed, so that only who
//! can read that file joins and no other program poses as the host
//! (`docs/architecture/collaboration.md`, "Security of the connections").
//!
//! The guest opens with [`MAGIC`]; the host answers with a random number; the guest sends its
//! own random number and a proof that it knows the key (a keyed BLAKE3 hash of the transcript:
//! [`MAGIC`] and both numbers); only then does the host prove the key over the same transcript,
//! so that it answers nobody who does not hold the key with anything keyed by it. The key
//! itself never crosses the network. The key and the random numbers come from the operating
//! system ([`getrandom`]); when it gives none, nothing is hosted and nobody connects. Each
//! direction then gets its own keys, derived from the key and the transcript: a message is a
//! frame of its length and a keyed hash of its number and length, checked before the message
//! is read (memory follows the bytes that arrive), its bytes encrypted with the BLAKE3 output
//! of the message's number as a key stream, and a keyed hash of the number, length and
//! encrypted bytes, checked before anything is passed on. The whole handshake has one deadline.
//! shortcut: a key in the session file instead of the TLS certificate of the ADR, whose
//! fingerprint guests would check (no crate of the workspace makes a certificate or exchanges
//! keys, and `ring` does not build for the browser that core builds for); like the
//! certificate, the key authenticates the host to the guests and needs no server; unlike it,
//! it is a secret every guest holds: who reads the session file (also off the wire of a share
//! that is not encrypted) reads and can send what the connections carry, and a copy read
//! later decrypts what was recorded of them (no forward secrecy).

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// What a guest sends first: the protocol and its version.
pub const MAGIC: &[u8; 12] = b"OECSHARE/2\r\n";
/// The longest message (a transaction that sets whole fields), as on one computer.
const MAX_MESSAGE: usize = 512 << 20;
/// How long the whole handshake may take, on either side: a deadline, not a wait per read,
/// so that a peer that sends a byte now and then is cut off all the same. A few seconds: a guest
/// on the network needs two round trips, and a slow peer holds one of the few places of
/// the host's handshakes ([`super::super::local::MAX_HANDSHAKES`]) no longer than that.
pub(crate) const HANDSHAKE: Duration = Duration::from_secs(3);
/// How long the host waits for the next message of a guest that proved the key, also in the
/// middle of one: a guest sends one request per connection and waits for its answer.
pub const IDLE: Duration = Duration::from_secs(60);
/// How often a read of the handshake looks whether the host cut the connection off.
const CUT_CHECK: Duration = Duration::from_millis(50);

const HOST_PROOF: &str = "OpenECraft share 2026-12-13 host proof";
const GUEST_PROOF: &str = "OpenECraft share 2026-12-13 guest proof";
const GUEST_CIPHER: &str = "OpenECraft share 2026-12-13 guest to host cipher";
const GUEST_MAC: &str = "OpenECraft share 2026-12-13 guest to host mac";
const HOST_CIPHER: &str = "OpenECraft share 2026-12-13 host to guest cipher";
const HOST_MAC: &str = "OpenECraft share 2026-12-13 host to guest mac";
const TRANSCRIPT: &str = "OpenECraft share 2026-12-13 transcript";
const NAME: &str = "OpenECraft share 2026-12-13 name";
/// The bytes of the keyed hash of the number and length of a frame.
const HEAD_TAG: usize = 16;

/// The key of a session, written into its session file (hexadecimal); overwritten when it goes.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret([u8; 32]);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(..)")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        for byte in &mut self.0 {
            // SAFETY: a valid and aligned byte of `self`; volatile, so that the write stays.
            unsafe { std::ptr::write_volatile(byte, 0) };
        }
    }
}

impl Secret {
    /// A new key from the random numbers of the operating system; an error when it gives none.
    pub fn random() -> io::Result<Secret> {
        fresh().map(Secret)
    }

    /// The key written as [`Secret::to_hex`]; none for another text.
    pub fn from_hex(text: &str) -> Option<Secret> {
        let text = text.trim();
        if text.len() != 64 || !text.is_ascii() {
            return None;
        }
        let mut key = [0; 32];
        for (i, byte) in key.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
        }
        Some(Secret(key))
    }

    pub fn to_hex(&self) -> String {
        hex(&self.0)
    }

    /// A name of the key that tells nothing of it: what the requests a host of this program
    /// has not answered yet are counted by (`local::Awaited`).
    pub fn name(&self) -> String {
        hex(&blake3::derive_key(NAME, &self.0)[..8])
    }

    /// A keyed hash of `label` and `parts`.
    fn proof(&self, label: &str, parts: &[&[u8]]) -> blake3::Hash {
        let mut h = blake3::Hasher::new_keyed(&blake3::derive_key(label, &self.0));
        for part in parts {
            h.update(part);
        }
        h.finalize()
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// 32 random bytes of the operating system; an error when it gives none.
pub(crate) fn fresh() -> io::Result<[u8; 32]> {
    random_from(getrandom::fill)
}

/// 32 bytes of `fill` (the random numbers of the operating system): an error when it fails,
/// never bytes of another source.
fn random_from(fill: impl FnOnce(&mut [u8]) -> Result<(), getrandom::Error>) -> io::Result<[u8; 32]> {
    let mut bytes = [0u8; 32];
    fill(&mut bytes).map_err(|e| io::Error::other(format!("the operating system gives no random numbers: {e}")))?;
    Ok(bytes)
}

/// The hash of the handshake the proofs and the keys of a connection are made of.
fn transcript(host: &[u8; 32], guest: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new_derive_key(TRANSCRIPT);
    h.update(MAGIC);
    h.update(host);
    h.update(guest);
    *h.finalize().as_bytes()
}

/// The keys of one direction and the number of its next message.
struct Keys {
    cipher: [u8; 32],
    mac: [u8; 32],
    count: u64,
}

impl Keys {
    fn new(secret: &Secret, cipher: &str, mac: &str, transcript: &[u8; 32]) -> Keys {
        let material = [&secret.0[..], transcript].concat();
        Keys { cipher: blake3::derive_key(cipher, &material), mac: blake3::derive_key(mac, &material), count: 0 }
    }

    /// Encrypts or decrypts `bytes` as the message of number `count`.
    fn stream(&self, count: u64, bytes: &mut [u8]) {
        let mut key = blake3::Hasher::new_keyed(&self.cipher);
        key.update(&count.to_le_bytes());
        let mut reader = key.finalize_xof();
        let mut block = [0u8; 4096];
        for chunk in bytes.chunks_mut(block.len()) {
            let stream = &mut block[..chunk.len()];
            reader.fill(stream);
            for (b, k) in chunk.iter_mut().zip(stream.iter()) {
                *b ^= k;
            }
        }
    }

    /// The keyed hash of the number and length of a frame, sent before its message.
    fn head(&self, count: u64, len: u32) -> [u8; HEAD_TAG] {
        let mut h = blake3::Hasher::new_keyed(&self.mac);
        h.update(b"head");
        h.update(&count.to_le_bytes());
        h.update(&len.to_le_bytes());
        let mut head = [0u8; HEAD_TAG];
        head.copy_from_slice(&h.finalize().as_bytes()[..HEAD_TAG]);
        head
    }

    fn tag(&self, count: u64, sealed: &[u8]) -> blake3::Hash {
        let mut h = blake3::Hasher::new_keyed(&self.mac);
        h.update(b"body");
        h.update(&count.to_le_bytes());
        h.update(&(sealed.len() as u64).to_le_bytes());
        h.update(sealed);
        h.finalize()
    }
}

/// Whether `a` and `b` are equal, in a time that does not depend on where they differ.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// An authenticated and sealed connection between a guest and the host of a share.
pub struct Sealed {
    stream: TcpStream,
    send: Keys,
    receive: Keys,
}

fn refused() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "the other side does not know the key of the session file")
}

/// Reads all of `buf` from `stream` by `deadline`: an error when it has not come by then,
/// however it trickles in, or once `cut` is set (on the host; looked at every [`CUT_CHECK`]: a read that
/// waits is not woken by a shutdown of the connection on every system).
fn read_by(stream: &mut TcpStream, buf: &mut [u8], deadline: Instant, cut: Option<&AtomicBool>) -> io::Result<()> {
    let mut filled = 0;
    while filled < buf.len() {
        if cut.is_some_and(|cut| cut.load(Ordering::SeqCst)) {
            return Err(io::Error::new(io::ErrorKind::ConnectionAborted, "the handshake was cut off"));
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "the handshake took too long"));
        }
        stream.set_read_timeout(Some(if cut.is_some() { left.min(CUT_CHECK) } else { left }))?;
        match stream.read(&mut buf[filled..]) {
            Ok(0) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
            Ok(n) => filled += n,
            Err(e) if matches!(e.kind(), io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// The guest's side of the handshake on `stream`: [`io::ErrorKind::PermissionDenied`] when the
/// host does not prove that it knows `secret` (another program, an old session file) or
/// refuses the guest's proof (it answers that with bytes that are no proof); a connection the
/// host closed or cut off before (a host that makes room for other handshakes, one that goes)
/// is another error, worth a new try.
pub fn connect(stream: TcpStream, secret: &Secret) -> io::Result<Sealed> {
    connect_within(stream, secret, HANDSHAKE)
}

fn connect_within(mut stream: TcpStream, secret: &Secret, limit: Duration) -> io::Result<Sealed> {
    let deadline = Instant::now() + limit;
    stream.set_write_timeout(Some(limit))?;
    stream.write_all(MAGIC)?;
    stream.flush()?;
    let mut host = [0u8; 32];
    read_by(&mut stream, &mut host, deadline, None)?;
    let guest = fresh()?;
    let t = transcript(&host, &guest);
    stream.write_all(&[&guest[..], secret.proof(GUEST_PROOF, &[&t]).as_bytes()].concat())?;
    stream.flush()?;
    let mut proof = [0u8; 32];
    read_by(&mut stream, &mut proof, deadline, None)?;
    if !same(&proof, secret.proof(HOST_PROOF, &[&t]).as_bytes()) {
        return Err(refused());
    }
    stream.set_read_timeout(Some(IDLE))?;
    stream.set_write_timeout(Some(IDLE))?;
    Ok(Sealed { stream, send: Keys::new(secret, GUEST_CIPHER, GUEST_MAC, &t), receive: Keys::new(secret, HOST_CIPHER, HOST_MAC, &t) })
}

/// The host's side of the handshake on `stream`: an error, nothing keyed by `secret` sent and
/// nothing passed on, when the guest does not prove that it knows `secret` within [`HANDSHAKE`].
pub fn accept(stream: TcpStream, secret: &Secret) -> io::Result<Sealed> {
    accept_within(stream, secret, HANDSHAKE, &AtomicBool::new(false))
}

/// [`accept`] that ends as soon as `cut` is set (the host made room for another handshake).
pub(crate) fn accept_unless(stream: TcpStream, secret: &Secret, cut: &AtomicBool) -> io::Result<Sealed> {
    accept_within(stream, secret, HANDSHAKE, cut)
}

fn accept_within(mut stream: TcpStream, secret: &Secret, limit: Duration, cut: &AtomicBool) -> io::Result<Sealed> {
    let deadline = Instant::now() + limit;
    stream.set_write_timeout(Some(limit))?;
    let mut hello = [0u8; 12];
    read_by(&mut stream, &mut hello, deadline, Some(cut))?;
    if &hello != MAGIC {
        return Err(refused());
    }
    let host = fresh()?;
    stream.write_all(&host)?;
    stream.flush()?;
    let mut answer = [0u8; 64];
    read_by(&mut stream, &mut answer, deadline, Some(cut))?;
    let guest: [u8; 32] = answer[..32].try_into().map_err(io::Error::other)?;
    let t = transcript(&host, &guest);
    if !same(&answer[32..], secret.proof(GUEST_PROOF, &[&t]).as_bytes()) {
        // Random bytes where the proof would be: the guest learns that it was refused (not cut
        // off, which it would try again), and nothing keyed by the key.
        _ = fresh().and_then(|noise| stream.write_all(&noise));
        return Err(refused());
    }
    stream.write_all(secret.proof(HOST_PROOF, &[&t]).as_bytes())?;
    stream.flush()?;
    stream.set_read_timeout(Some(IDLE))?;
    stream.set_write_timeout(Some(IDLE))?;
    Ok(Sealed { stream, send: Keys::new(secret, HOST_CIPHER, HOST_MAC, &t), receive: Keys::new(secret, GUEST_CIPHER, GUEST_MAC, &t) })
}

impl Sealed {
    /// The connection the messages go over (timeouts).
    pub fn stream(&self) -> &TcpStream {
        &self.stream
    }

    /// Seals and sends `message`.
    pub fn send(&mut self, message: &[u8]) -> io::Result<()> {
        let len = u32::try_from(message.len()).ok().filter(|&n| n as usize <= MAX_MESSAGE).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "message too long"))?;
        let count = self.send.count;
        self.send.count += 1;
        let mut sealed = message.to_vec();
        self.send.stream(count, &mut sealed);
        let tag = self.send.tag(count, &sealed);
        let mut frame = Vec::with_capacity(sealed.len() + 4 + HEAD_TAG + 32);
        frame.extend_from_slice(&len.to_be_bytes());
        frame.extend_from_slice(&self.send.head(count, len));
        frame.extend_from_slice(&sealed);
        frame.extend_from_slice(tag.as_bytes());
        self.stream.write_all(&frame)?;
        self.stream.flush()
    }

    /// The next message; none when the other side closed between two. An error for a message
    /// whose hashes do not hold (changed on the way, replayed, of another connection); a
    /// length that does not hold is refused before the message is read.
    pub fn receive(&mut self) -> io::Result<Option<Vec<u8>>> {
        let mut head = [0u8; 4 + HEAD_TAG];
        match self.stream.read_exact(&mut head) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e),
        }
        let changed = || io::Error::new(io::ErrorKind::InvalidData, "a message of the connection was changed");
        let count = self.receive.count;
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]);
        if !same(&head[4..], &self.receive.head(count, len)) {
            return Err(changed());
        }
        let len = len as usize;
        if len > MAX_MESSAGE {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "message too long"));
        }
        // Grown as the bytes come, not made room for at once.
        let mut sealed = Vec::new();
        (&mut self.stream).take(len as u64).read_to_end(&mut sealed)?;
        if sealed.len() != len {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
        }
        let mut tag = [0u8; 32];
        self.stream.read_exact(&mut tag)?;
        if !same(&tag, self.receive.tag(count, &sealed).as_bytes()) {
            return Err(changed());
        }
        self.receive.count += 1;
        self.receive.stream(count, &mut sealed);
        Ok(Some(sealed))
    }
}

#[cfg(test)]
mod tests;
