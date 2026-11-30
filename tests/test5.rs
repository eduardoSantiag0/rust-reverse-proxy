use redes_proxy::balance::*;
use std::{net::SocketAddr, sync::mpsc, thread};
fn addrs() -> Vec<SocketAddr> { (9001..=9003).map(|p| format!("127.0.0.1:{p}").parse().unwrap()).collect() }
#[test]
fn round_robin() {
    let a = addrs(); let lb = Balancer::new(Algorithm::RoundRobin, a.clone());
    let selected: Vec<_> = (0..6).map(|_| lb.acquire().unwrap().address()).collect();
    assert_eq!(selected, a.repeat(2));
}
#[test]
fn least_connections_reservation_and_release() {
    let lb = Balancer::new(Algorithm::LeastConnections, addrs());
    let a = lb.acquire().unwrap(); let b = lb.acquire().unwrap(); let c = lb.acquire().unwrap();
    assert_ne!(a.address(),b.address()); assert_ne!(b.address(),c.address()); assert_ne!(a.address(),c.address());
    let addr = b.address(); drop(b); assert_eq!(lb.acquire().unwrap().address(),addr);
    drop(a); drop(c); assert!(lb.snapshot().iter().all(|u| u.active == 0));
}
#[test]
fn concurrent_reservations() {
    let lb = Balancer::new(Algorithm::LeastConnections, addrs());
    let (ready_tx, ready_rx) = mpsc::channel();
    let mut workers = Vec::new();
    let mut release = Vec::new();
    for _ in 0..3 {
        let lb = lb.clone(); let ready = ready_tx.clone();
        let (tx, rx) = mpsc::channel(); release.push(tx);
        workers.push(thread::spawn(move || {
            let lease = lb.acquire().unwrap(); ready.send(()).unwrap();
            let _ = rx.recv_timeout(std::time::Duration::from_secs(3)); drop(lease);
        }));
    }
    for _ in 0..3 { ready_rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap(); }
    let counts: Vec<_> = lb.snapshot().iter().map(|u|u.active).collect();
    for tx in release { let _ = tx.send(()); }
    for w in workers { w.join().unwrap(); }
    assert_eq!(counts, vec![1,1,1]);
}
