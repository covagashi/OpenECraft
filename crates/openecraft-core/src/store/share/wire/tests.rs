use super::*;
use std::net::{Ipv4Addr, TcpListener};

/// A host on loopback that accepts one guest with `secret` and echoes its messages back.
fn echo(secret: Secret) -> (u16, std::thread::JoinHandle<io::Result<usize>>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let thread = std::thread::spawn(move || {
        let (stream, _) = listener.accept()?;
        let mut wire = accept(stream, &secret)?;
        let mut n = 0;
        while let Some(message) = wire.receive()? {
            wire.send(&message)?;
            n += 1;
        }
        Ok(n)
    });
    (port, thread)
}

#[test]
fn a_guest_with_the_key_talks_to_the_host_and_the_key_never_crosses_the_network() {
    let secret = Secret::random();
    assert_eq!(Secret::from_hex(&secret.to_hex()), Some(secret.clone()));
    assert_ne!(Secret::random(), secret, "a new key every time");
    let (port, host) = echo(secret.clone());
    let mut wire = connect(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap(), &secret).unwrap();
    for message in [&b"{\"fold\":null}"[..], &[], &vec![7u8; 100_000]] {
        wire.send(message).unwrap();
        assert_eq!(wire.receive().unwrap().as_deref(), Some(message));
    }
    drop(wire);
    assert_eq!(host.join().unwrap().unwrap(), 3);
}

#[test]
fn what_a_guest_sends_holds_neither_the_key_nor_the_message_in_plain() {
    let secret = Secret::random();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (host_secret, recorded) = (secret.clone(), std::sync::Arc::new(std::sync::Mutex::new(Vec::new())));
    let record = std::sync::Arc::clone(&recorded);
    // A host that records the bytes it reads after the handshake.
    let host = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut copy = stream.try_clone().unwrap();
        let mut wire = accept(stream, &host_secret).unwrap();
        wire.send(b"ready").unwrap();
        let mut bytes = Vec::new();
        _ = copy.read_to_end(&mut bytes);
        record.lock().unwrap().extend(bytes);
    });
    let mut wire = connect(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap(), &secret).unwrap();
    assert_eq!(wire.receive().unwrap().as_deref(), Some(&b"ready"[..]));
    wire.send(b"rename_page Main circuit").unwrap();
    drop(wire);
    host.join().unwrap();
    let bytes = recorded.lock().unwrap().clone();
    assert!(!bytes.is_empty());
    let has = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
    assert!(!has(b"Main circuit") && !has(&secret.0) && !has(secret.to_hex().as_bytes()));
}

#[test]
fn a_guest_without_the_key_is_refused_and_a_host_without_it_is_not_believed() {
    let (port, host) = echo(Secret::random());
    let wrong = connect(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap(), &Secret::random());
    assert_eq!(wrong.err().map(|e| e.kind()), Some(io::ErrorKind::PermissionDenied), "the host's proof does not hold for this key");
    assert!(host.join().unwrap().is_err(), "the host passes nothing on");
    // A guest that skips the proof (an old program speaking the protocol of one computer).
    let (port, host) = echo(Secret::random());
    let mut plain = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    plain.write_all(b"{\"v\":1,\"key\":\"0123456789abcdef\",\"request\":\"fold\"}\n").unwrap();
    assert!(host.join().unwrap().is_err());
}

#[test]
fn a_message_changed_on_the_way_is_refused() {
    let secret = Secret::random();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let host_secret = secret.clone();
    let host = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut wire = accept(stream, &host_secret).unwrap();
        wire.receive()
    });
    let mut wire = connect(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap(), &secret).unwrap();
    // A frame sealed for another number (replayed): its hash does not hold.
    wire.send.count = 5;
    wire.send(b"apply").unwrap();
    assert_eq!(host.join().unwrap().err().map(|e| e.kind()), Some(io::ErrorKind::InvalidData));
}
