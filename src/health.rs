use crate::{balance::Balancer, config::Config, http, logging::{AccessLog, write_access_log}};
use std::{
    io::{self, BufReader, Write},
    net::{SocketAddr, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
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
            let start = Instant::now();
            let previous = balancer.snapshot();
            for upstream in &previous {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let ok = probe(upstream.address, &config);
                balancer.record_probe(upstream.address, ok, threshold);
            }
            for (before, after) in previous.iter().zip(balancer.snapshot()) {
                if before.healthy != after.healthy {
                    let _ = write_access_log(&mut io::stderr().lock(), &AccessLog {
                        method: if after.healthy { "HEALTH_UP" } else { "HEALTH_DOWN" },
                        target: "/health",
                        upstream: Some(after.address),
                        status: None,
                        elapsed: start.elapsed(),
                        bytes_sent: 0,
                        error: if after.healthy { None } else { Some("upstream_indisponivel") },
                    });
                }
            }
            thread::park_timeout(interval);
        }
    })
}
