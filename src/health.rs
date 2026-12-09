use crate::{balance::Balancer, config::Config, http};
use std::{
    io::{BufReader, Write},
    net::{SocketAddr, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub fn probe(address: SocketAddr, config: &Config) -> bool {

    let connect_timeout = Duration::from_millis(500);
    let path = "/health"; 

    let Ok(mut stream) = TcpStream::connect_timeout(&address, connect_timeout) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(connect_timeout));
    let _ = stream.set_write_timeout(Some(connect_timeout));

    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    );
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }

    let mut reader = BufReader::new(stream);
    match http::read_response_head(&mut reader, "GET", &config.limits) {
        Ok(res) => (200..300).contains(&res.status),
        Err(_) => false,
    }
}

pub fn start(balancer: Balancer, config: Config, stop: Arc<AtomicBool>) -> JoinHandle<()> {
    let interval = Duration::from_secs(5);
    let threshold = 3;

    thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            for upstream in balancer.snapshot() {
                let ok = probe(upstream.address, &config);
                balancer.record_probe(upstream.address, ok, threshold);
            }
            thread::sleep(interval);
        }
    })
}
