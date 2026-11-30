use redes_proxy::http::*;
use std::io::{self, Cursor, Read, Write};

#[test]
fn exact_length_leaves_following_bytes() {
    let mut input=Cursor::new(b"abcdefNEXT"); let mut output=Vec::new();
    assert_eq!(copy_body(&mut input,&mut output,BodyKind::Length(6),&Limits::default()).unwrap(),6);
    assert_eq!(output,b"abcdef"); let mut rest=Vec::new(); input.read_to_end(&mut rest).unwrap(); assert_eq!(rest,b"NEXT");
}
#[test]
fn incomplete_and_over_limit() {
    assert!(copy_body(&mut Cursor::new(b"abc"),&mut Vec::new(),BodyKind::Length(4),&Limits::default()).is_err());
    let lim=Limits { max_header_bytes:128,max_body_bytes:3 };
    assert!(copy_body(&mut Cursor::new(b"abcd"),&mut Vec::new(),BodyKind::UntilEof,&lim).is_err());
}
struct Generated { remaining: usize, written: std::rc::Rc<std::cell::Cell<usize>>, produced: usize }
impl Read for Generated {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // A full-body buffering implementation cannot read indefinitely before writing.
        assert!(self.produced - self.written.get() <= 256 * 1024, "too much read-ahead");
        assert!(buf.len() <= 256 * 1024, "unbounded buffer");
        let n=buf.len().min(self.remaining); buf[..n].fill(0xab); self.remaining-=n; self.produced+=n; Ok(n)
    }
}
struct Sink(std::rc::Rc<std::cell::Cell<usize>>);
impl Write for Sink {
    fn write(&mut self, buf:&[u8])->io::Result<usize> { assert!(buf.iter().all(|b|*b==0xab)); let n=buf.len().min(137); self.0.set(self.0.get()+n); Ok(n) }
    fn flush(&mut self)->io::Result<()> { Ok(()) }
}
#[test]
fn progressive_copy_with_partial_writes() {
    let n=2*1024*1024; let written=std::rc::Rc::new(std::cell::Cell::new(0));
    let mut r=Generated { remaining:n,written:written.clone(),produced:0 }; let mut w=Sink(written.clone());
    assert_eq!(copy_body(&mut r,&mut w,BodyKind::Length(n as u64),&Limits::default()).unwrap(),n as u64); assert_eq!(written.get(),n);
}
