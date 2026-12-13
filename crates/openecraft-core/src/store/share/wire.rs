//! The connection of a guest to the host of a project folder on a network share (ADR 0008):
//! authenticated both ways by the key of the host's session file and sealed, so that only who
//! can read the share joins and no other machine poses as the host.
//!
//! The guest opens with [`MAGIC`] and a random number; the host answers with its own random
//! number and a proof that it knows the key (a keyed BLAKE3 hash of both numbers), and the
//! guest with its proof. The key itself never crosses the network. Each direction then gets
//! its own keys, derived from the key and both numbers: a message is a frame of its length,
//! its bytes encrypted with the BLAKE3 output of the message's number as a key stream, and a
//! keyed hash of the number, length and encrypted bytes, checked before anything is read.
//! shortcut: a key in the session file instead of the TLS certificate of the ADR, whose
//! fingerprint guests would check (no crate of the workspace makes a certificate, and `ring`
//! does not build for the browser that core builds for); like the certificate, the key
//! authenticates the host to the guests and needs no server; unlike it, a copy of the share's
//! session file read later decrypts what was recorded of the connections (no forward secrecy).

use crate::uuid;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// What a guest sends first: the protocol and its version.
pub const MAGIC: &[u8; 12] = b"OECSHARE/1\r\n";
/// The longest message (a transaction that sets whole fields), as on one computer.
const MAX_MESSAGE: usize = 512 << 20;
/// How long the host waits for the guest's part of the handshake, and a guest for the host's.
pub(crate) const HANDSHAKE: Duration = Duration::from_secs(10);
/// How long the host waits for the next message of a guest that proved the key, also in the
/// middle of one: a guest sends one request per connection and waits for its answer.
pub const IDLE: Duration = Duration::from_secs(60);

const HOST_PROOF: &str = "OpenECraft share 2026-12-12 host proof";
const GUEST_PROOF: &str = "OpenECraft share 2026-12-12 guest proof";
const GUEST_CIPHER: &str = "OpenECraft share 2026-12-12 guest to host cipher";
const GUEST_MAC: &str = "OpenECraft share 2026-12-12 guest to host mac";
const HOST_CIPHER: &str = "OpenECraft share 2026-12-12 host to guest cipher";
const HOST_MAC: &str = "OpenECraft share 2026-12-12 host to guest mac";

/// The key of a session on a share, written into its session file (hexadecimal).
#[derive(Clone, PartialEq, Eq)]
pub struct Secret([u8; 32]);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(..)")
    }
}

impl Secret {
    /// A new key from the random numbers of the program ([`uuid::random`]).
    pub fn random() -> Secret {
        Secret(fresh())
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
        self.0.iter().map(|b| format!("{b:02x}")).collect()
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

/// 32 random bytes: the random numbers of the program, hashed.
fn fresh() -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    for _ in 0..8 {
        h.update(&uuid::random().to_le_bytes());
    }
    h.update(&std::process::id().to_le_bytes());
    *h.finalize().as_bytes()
}

/// The keys of one direction and the number of its next message.
struct Keys {
    cipher: [u8; 32],
    mac: [u8; 32],
    count: u64,
}

impl Keys {
    fn new(secret: &Secret, cipher: &str, mac: &str, guest: &[u8; 32], host: &[u8; 32]) -> Keys {
        let material = [&secret.0[..], guest, host].concat();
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

    fn tag(&self, count: u64, sealed: &[u8]) -> blake3::Hash {
        let mut h = blake3::Hasher::new_keyed(&self.mac);
        h.update(&count.to_le_bytes());
        h.update(&(sealed.len() as u64).to_le_bytes());
        h.update(sealed);
        h.finalize()
    }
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

/// The guest's side of the handshake on `stream`: an error when the host does not prove that
/// it knows `secret` (another machine, an old session file) or refuses the guest's proof.
pub fn connect(mut stream: TcpStream, secret: &Secret) -> io::Result<Sealed> {
    let guest = fresh();
    stream.write_all(&[&MAGIC[..], &guest].concat())?;
    stream.flush()?;
    let mut answer = [0u8; 64];
    stream.read_exact(&mut answer).map_err(|e| if e.kind() == io::ErrorKind::UnexpectedEof { refused() } else { e })?;
    let host: [u8; 32] = answer[..32].try_into().map_err(io::Error::other)?;
    let proof: [u8; 32] = answer[32..].try_into().map_err(io::Error::other)?;
    // Constant time: `Hash` compares so.
    if blake3::Hash::from(proof) != secret.proof(HOST_PROOF, &[&guest, &host]) {
        return Err(refused());
    }
    stream.write_all(secret.proof(GUEST_PROOF, &[&guest, &host]).as_bytes())?;
    stream.flush()?;
    Ok(Sealed { stream, send: Keys::new(secret, GUEST_CIPHER, GUEST_MAC, &guest, &host), receive: Keys::new(secret, HOST_CIPHER, HOST_MAC, &guest, &host) })
}

/// The host's side of the handshake on `stream`: an error, and nothing passed on, when the
/// guest does not prove that it knows `secret`.
pub fn accept(mut stream: TcpStream, secret: &Secret) -> io::Result<Sealed> {
    stream.set_read_timeout(Some(HANDSHAKE))?;
    let mut hello = [0u8; 44];
    stream.read_exact(&mut hello)?;
    if &hello[..12] != MAGIC {
        return Err(refused());
    }
    let guest: [u8; 32] = hello[12..].try_into().map_err(io::Error::other)?;
    let host = fresh();
    stream.write_all(&[&host[..], secret.proof(HOST_PROOF, &[&guest, &host]).as_bytes()].concat())?;
    stream.flush()?;
    let mut proof = [0u8; 32];
    stream.read_exact(&mut proof)?;
    if blake3::Hash::from(proof) != secret.proof(GUEST_PROOF, &[&guest, &host]) {
        return Err(refused());
    }
    stream.set_read_timeout(Some(IDLE))?;
    Ok(Sealed { stream, send: Keys::new(secret, HOST_CIPHER, HOST_MAC, &guest, &host), receive: Keys::new(secret, GUEST_CIPHER, GUEST_MAC, &guest, &host) })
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
        let mut frame = Vec::with_capacity(sealed.len() + 36);
        frame.extend_from_slice(&len.to_be_bytes());
        frame.extend_from_slice(&sealed);
        frame.extend_from_slice(tag.as_bytes());
        self.stream.write_all(&frame)?;
        self.stream.flush()
    }

    /// The next message; none when the other side closed between two. An error for a message
    /// whose hash does not hold (changed on the way, replayed, of another connection).
    pub fn receive(&mut self) -> io::Result<Option<Vec<u8>>> {
        let mut len = [0u8; 4];
        match self.stream.read_exact(&mut len) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e),
        }
        let len = u32::from_be_bytes(len) as usize;
        if len > MAX_MESSAGE {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "message too long"));
        }
        let mut sealed = vec![0u8; len];
        self.stream.read_exact(&mut sealed)?;
        let mut tag = [0u8; 32];
        self.stream.read_exact(&mut tag)?;
        let count = self.receive.count;
        if blake3::Hash::from(tag) != self.receive.tag(count, &sealed) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "a message of the connection was changed"));
        }
        self.receive.count += 1;
        self.receive.stream(count, &mut sealed);
        Ok(Some(sealed))
    }
}

#[cfg(test)]
mod tests;
