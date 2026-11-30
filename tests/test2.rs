mod common;
use common::Fragmented;
use redes_proxy::http::*;
use std::io::{BufReader, Cursor, Read};

#[test]
fn fragmented_head_and_binary_body() {
    let data = b"PUT /files/a?q=1 HTTP/1.1\r\nHost: localhost\r\ncOnTeNt-LeNgTh: 4\r\n\r\n\x00\xff\x01\x02";
    for n in [1, 3, 1024] {
        let mut r = BufReader::new(Fragmented { inner: Cursor::new(data), n });
        let h = read_request_head(&mut r, &Limits::default()).unwrap();
        assert_eq!(h.method, "PUT"); assert_eq!(h.target, "/files/a?q=1"); assert_eq!(h.version, "HTTP/1.1");
        assert_eq!(h.body, BodyKind::Length(4)); assert!(h.headers.iter().any(|x| x.name.eq_ignore_ascii_case("host") && x.value == b"localhost"));
        let mut body = Vec::new(); r.read_to_end(&mut body).unwrap(); assert_eq!(body, b"\x00\xff\x01\x02");
    }
}
#[test]
fn invalid_or_unsupported_framing() {
    for raw in [
        "GET / HTTP/1.1\r\nHost: x\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\n",
        "POST / HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\nContent-Length: 2\r\n\r\n",
        "POST / HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n",
        "GET / HTTP/1.1\r\nHost: x\r\nContent-Length: -1\r\n\r\n",
        "GET / HTTP/1.1\r\nHost: x\r\nBad Header: x\r\n\r\n",
        "GET / HTTP/1.1\r\nHost: x\r\n",
    ] { assert!(read_request_head(&mut Cursor::new(raw), &Limits::default()).is_err(), "{raw:?}"); }
}
#[test]
fn limits() {
    let raw = b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 99\r\n\r\n";
    assert!(read_request_head(&mut Cursor::new(raw), &Limits { max_header_bytes: 128, max_body_bytes: 8 }).is_err());
    assert!(read_request_head(&mut Cursor::new(raw), &Limits { max_header_bytes: 16, max_body_bytes: 100 }).is_err());
}
