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
    let secret = Secret::random().unwrap();
    assert_eq!(Secret::from_hex(&secret.to_hex()), Some(secret.clone()));
    assert_ne!(Secret::random().unwrap(), secret, "a new key every time");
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
    let secret = Secret::random().unwrap();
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
    let (port, host) = echo(Secret::random().unwrap());
    let wrong = connect(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap(), &Secret::random().unwrap());
    assert_eq!(wrong.err().map(|e| e.kind()), Some(io::ErrorKind::PermissionDenied), "the host's proof does not hold for this key");
    assert!(host.join().unwrap().is_err(), "the host passes nothing on");
    // A guest that skips the proof (an old program speaking the protocol of one computer).
    let (port, host) = echo(Secret::random().unwrap());
    let mut plain = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    plain.write_all(b"{\"v\":1,\"key\":\"0123456789abcdef\",\"request\":\"fold\"}\n").unwrap();
    assert!(host.join().unwrap().is_err());
}

#[test]
fn a_message_changed_on_the_way_is_refused() {
    let secret = Secret::random().unwrap();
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

/// What a peer that never proves the key reads from the host: the host proves nothing to it.
#[test]
fn a_peer_that_does_not_prove_the_key_gets_no_proof_of_the_host() {
    let secret = Secret::random().unwrap();
    let (port, host) = echo(secret.clone());
    let mut peer = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    peer.write_all(MAGIC).unwrap();
    // Its nonce and a proof it cannot make.
    peer.write_all(&[9u8; 64]).unwrap();
    let mut answer = Vec::new();
    _ = peer.read_to_end(&mut answer);
    assert_eq!(answer.len(), 64, "the host's number and bytes in place of its proof");
    let t = transcript(answer[..32].try_into().unwrap(), &[9u8; 32]);
    assert_ne!(&answer[32..], secret.proof(HOST_PROOF, &[&t]).as_bytes(), "nothing keyed by the key");
    assert!(host.join().unwrap().is_err());
}

/// A length changed on the way is refused before the host makes room for it or waits for it.
#[test]
fn a_changed_length_is_refused_before_the_message_is_read() {
    let secret = Secret::random().unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let host_secret = secret.clone();
    let host = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut wire = accept(stream, &host_secret).unwrap();
        wire.stream().set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        wire.receive()
    });
    let wire = connect(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap(), &secret).unwrap();
    // The frame of a message of 512 MiB, of which nothing follows: the connection stays open.
    let mut raw = wire.stream().try_clone().unwrap();
    raw.write_all(&[0x1f, 0xff, 0xff, 0xff]).unwrap();
    raw.write_all(&[0u8; 16]).unwrap();
    let start = std::time::Instant::now();
    let kind = host.join().unwrap().err().map(|e| e.kind());
    assert_eq!(kind, Some(io::ErrorKind::InvalidData));
    assert!(start.elapsed() < Duration::from_secs(2));
    drop(wire);
}

#[test]
fn the_key_and_the_numbers_of_the_handshake_are_the_operating_systems_or_none() {
    assert_eq!(random_from(|bytes| {
        bytes.fill(7);
        Ok(())
    })
    .unwrap(), [7u8; 32], "the bytes of the operating system, nothing mixed in");
    // When it has none, there is no key: nothing is hosted, nobody connects.
    assert!(random_from(|_| Err(getrandom::Error::UNSUPPORTED)).is_err());
    assert_ne!(fresh().unwrap(), fresh().unwrap());
    assert_ne!(Secret::random().unwrap().name(), Secret::random().unwrap().name());
    let secret = Secret::random().unwrap();
    assert!(!secret.to_hex().contains(&secret.name()), "the name tells nothing of the key");
}

#[test]
fn a_peer_that_trickles_the_handshake_is_cut_off_at_its_deadline() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let host = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let start = std::time::Instant::now();
        let accepted = accept_within(stream, &Secret::random().unwrap(), Duration::from_millis(400), &AtomicBool::new(false));
        (accepted.err().map(|e| e.kind()), start.elapsed())
    });
    let mut peer = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    // A byte of the hello every 100 ms: each read is quick, the whole would take 1.2 s.
    for byte in MAGIC {
        if peer.write_all(&[*byte]).is_err() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let (kind, took) = host.join().unwrap();
    assert_eq!(kind, Some(io::ErrorKind::TimedOut));
    assert!(took < Duration::from_millis(900), "{took:?}");
}

#[test]
fn a_guest_of_the_first_version_is_refused() {
    let (port, host) = echo(Secret::random().unwrap());
    let mut old = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    old.write_all(&[&b"OECSHARE/1\r\n"[..], &[1u8; 32]].concat()).unwrap();
    assert_eq!(host.join().unwrap().err().map(|e| e.kind()), Some(io::ErrorKind::PermissionDenied));
}

#[test]
fn a_host_that_cuts_the_handshake_off_is_no_refusal() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    // A host that makes room for other handshakes: it closes this one after its number.
    let host = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut hello = [0u8; 12];
        stream.read_exact(&mut hello).unwrap();
        stream.write_all(&[5u8; 32]).unwrap();
        _ = stream.shutdown(std::net::Shutdown::Both);
    });
    let cut = connect(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap(), &Secret::random().unwrap());
    host.join().unwrap();
    let kind = cut.err().map(|e| e.kind());
    assert!(kind.is_some() && kind != Some(io::ErrorKind::PermissionDenied), "{kind:?}: the guest tries again");
}
