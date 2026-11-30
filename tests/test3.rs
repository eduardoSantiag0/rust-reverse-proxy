mod common;
use common::*;
use redes_proxy::{http::*, config::Config, proxy::forward_http};
use std::{io::{Cursor, Read}, net::{TcpListener, Shutdown}, thread};

#[test]
fn response_framing() {
    for (raw, method, expected) in [
        ("HTTP/1.1 200 OK\r\nContent-Length: 42\r\n\r\n", "GET", BodyKind::Length(42)),
        ("HTTP/1.1 200 OK\r\nContent-Length: 42\r\n\r\n", "HEAD", BodyKind::None),
        ("HTTP/1.1 204 No Content\r\n\r\n", "GET", BodyKind::None),
        ("HTTP/1.1 304 Not Modified\r\nContent-Length: 42\r\n\r\n", "GET", BodyKind::None),
        ("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n", "GET", BodyKind::UntilEof),
    ] { assert_eq!(read_response_head(&mut Cursor::new(raw), method, &Limits::default()).unwrap().body, expected); }
}
#[test]
fn forward_and_filter_headers() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap(); let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let (mut client, proxy) = pair();
    let w = thread::spawn(move || forward_http(proxy, addr, &Config::default()));
    send(&mut client, b"PUT /files/x HTTP/1.1\r\nHost: localhost\r\nConnection: close, X-Hop\r\nX-Hop: private\r\nContent-Length: 4\r\n\r\n\0\xffab");
    client.shutdown(Shutdown::Write).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let mut upstream = loop { match listener.accept() { Ok((s,_)) => break s, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && std::time::Instant::now() < deadline => thread::sleep(std::time::Duration::from_millis(5)), Err(e) => panic!("upstream: {e}") } };
    timeout(&upstream);
    let h = String::from_utf8(read_head(&mut upstream)).unwrap().to_ascii_lowercase();
    assert!(h.starts_with("put /files/x http/1.1")); assert!(h.contains("via:")); assert!(!h.contains("x-hop:"));
    let mut body = [0;4]; upstream.read_exact(&mut body).unwrap(); assert_eq!(&body,b"\0\xffab");
    send(&mut upstream,b"HTTP/1.1 201 Created\r\nContent-Length: 4\r\nConnection: close, X-Hop\r\nX-Hop: hidden\r\n\r\n\0\xffab"); upstream.shutdown(Shutdown::Write).unwrap();
    let response = read_all(client); assert_status(&response,201); assert!(response.ends_with(b"\0\xffab"));
    let head = String::from_utf8_lossy(&response).to_ascii_lowercase(); assert!(head.contains("via:")); assert!(!head.contains("x-hop:"));
    w.join().unwrap().unwrap();
}
