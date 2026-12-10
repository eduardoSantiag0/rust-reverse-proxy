use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const CLEANUP_INTERVAL: Duration = Duration::from_secs(60);

struct Bucket {
    tokens: usize,
    last_refill: u128,
}

struct State {
    buckets: HashMap<IpAddr, Bucket>,
    last_cleanup: u128,
}

#[derive(Clone)]
pub struct RateLimiter {
    state: Arc<Mutex<State>>,
    capacity: usize,
    refill_interval: u128,
    start: Instant,
}

impl RateLimiter {
    pub fn new(capacity: usize, refill_interval: Duration) -> Self {
        assert!(
            !refill_interval.is_zero(),
            "o intervalo de reposição deve ser positivo"
        );
        Self {
            state: Arc::new(Mutex::new(State {
                buckets: HashMap::new(),
                last_cleanup: 0,
            })),
            capacity,
            refill_interval: refill_interval.as_nanos(),
            start: Instant::now(),
        }
    }

    pub fn allow(&self, ip: IpAddr) -> bool {
        if self.capacity == 0 {
            return false;
        }

        let mut state = self.state.lock().unwrap();
        let now = self.start.elapsed().as_nanos();

        if now - state.last_cleanup >= CLEANUP_INTERVAL.as_nanos() {
            state.buckets.retain(|_, bucket| {
                let refills = (now - bucket.last_refill) / self.refill_interval;
                refills < (self.capacity - bucket.tokens) as u128
            });
            state.last_cleanup = now;
        }

        let bucket = state.buckets.entry(ip.to_canonical()).or_insert(Bucket {
            tokens: self.capacity,
            last_refill: now,
        });
        let elapsed = now - bucket.last_refill;
        let refills = elapsed / self.refill_interval;
        let missing = (self.capacity - bucket.tokens) as u128;

        if refills >= missing {
            bucket.tokens = self.capacity;
            bucket.last_refill = now;
        } else {
            bucket.tokens += refills as usize;
            bucket.last_refill = now - elapsed % self.refill_interval;
        }

        if bucket.tokens == 0 {
            return false;
        }
        bucket.tokens -= 1;
        true
    }
}
