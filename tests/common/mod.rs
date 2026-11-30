#![allow(dead_code)]
use std::{io::{self, Read, Write}, net::{TcpListener, TcpStream}, time::Duration};

pub fn pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let a = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (b, _) = listener.accept().unwrap();
    for s in [&a, &b] {
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s.set_write_timeout(Some(Duration::from_secs(3))).unwrap();
    }
    (a, b)
}
pub fn timeout(stream: &TcpStream) {
    stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    stream.set_write_timeout(Some(Duration::from_secs(3))).unwrap();
}
/// Read adapter that returns at most n bytes per read.
pub struct Fragmented<R> { pub inner: R, pub n: usize }
impl<R: Read> Read for Fragmented<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.n.min(buf.len()); self.inner.read(&mut buf[..n])
    }
}
pub fn read_head(s: &mut impl Read) -> Vec<u8> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut b = [0]; s.read_exact(&mut b).unwrap(); head.push(b[0]);
        assert!(head.len() <= 65536);
    }
    head
}
pub fn read_all(mut s: impl Read) -> Vec<u8> { let mut b = Vec::new(); s.read_to_end(&mut b).unwrap(); b }
pub fn assert_status(bytes: &[u8], code: u16) {
    let head = String::from_utf8_lossy(bytes);
    assert!(head.starts_with(&format!("HTTP/1.1 {code} ")) || head.starts_with(&format!("HTTP/1.0 {code} ")), "{head}");
}
pub fn send(s: &mut TcpStream, b: &[u8]) { s.write_all(b).unwrap(); }
