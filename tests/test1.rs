mod common;
use common::*;
use redes_proxy::tcp::relay;
use std::{io::{Read, Write}, net::Shutdown, thread};

#[test]
fn bidirectional_binary_and_half_close() {
    let (mut client, proxy_in) = pair(); let (proxy_out, mut upstream) = pair();
    let worker = thread::spawn(move || relay(proxy_in, proxy_out));
    // Server speaks first, even while client has not sent anything.
    send(&mut upstream, b"ready");
    let mut hello = [0; 5]; client.read_exact(&mut hello).unwrap(); assert_eq!(&hello, b"ready");
    let data: Vec<u8> = (0..100_000).map(|i| (i % 251) as u8).collect();
    let expected = data.clone();
    let backend = thread::spawn(move || {
        let mut received = Vec::new(); upstream.read_to_end(&mut received).unwrap();
        assert_eq!(received, expected); upstream.write_all(b"finished").unwrap();
        upstream.shutdown(Shutdown::Write).unwrap();
    });
    client.write_all(&data).unwrap(); client.shutdown(Shutdown::Write).unwrap();
    assert_eq!(read_all(client), b"finished"); backend.join().unwrap(); worker.join().unwrap().unwrap();
}
