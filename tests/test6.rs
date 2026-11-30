mod common;
use common::*;
use redes_proxy::{balance::*, config::Config, proxy::forward_http, health::probe};
use std::{net::{TcpListener, Shutdown}, thread, time::Duration};
#[test]
fn health_threshold_and_recovery() {
    let a = "127.0.0.1:9001".parse().unwrap(); let lb = Balancer::new(Algorithm::RoundRobin, vec![a]);
    lb.record_probe(a,false,2); assert!(lb.acquire().is_some());
    lb.record_probe(a,false,2); assert!(lb.acquire().is_none());
    lb.record_probe(a,true,2); assert_eq!(lb.acquire().unwrap().address(),a);
}
#[test]
fn probe_checks_http_status() {
    for (code,expected) in [(200,true),(503,false)] {
        let listener=TcpListener::bind("127.0.0.1:0").unwrap(); let addr=listener.local_addr().unwrap();
        let t=thread::spawn(move || { let (mut s,_)=listener.accept().unwrap(); timeout(&s); let h=read_head(&mut s); assert!(h.starts_with(b"GET /health HTTP/1.")); send(&mut s,format!("HTTP/1.1 {code} Status\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()); });
        assert_eq!(probe(addr,&Config::default()),expected); t.join().unwrap();
    }
}
#[test]
fn refused_upstream_is_502() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap(); let addr=listener.local_addr().unwrap(); drop(listener);
    let (mut client, proxy)=pair(); let w=thread::spawn(move || { let config=Config { connect_timeout: Duration::from_millis(300), ..Config::default() }; let _=forward_http(proxy,addr,&config); });
    send(&mut client,b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n"); client.shutdown(Shutdown::Write).unwrap();
    assert_status(&read_all(client),502); w.join().unwrap();
}
