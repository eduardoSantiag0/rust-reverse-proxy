use std::{net::SocketAddr, sync::{Arc, Mutex}};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm { RoundRobin, LeastConnections }

impl Algorithm {

    fn select(&self, state: &mut State) -> Option<usize> {
        let len = state.upstreams.len();
        if len == 0 {
            return None;
        }

        match self {
            Algorithm::RoundRobin => {
                for i in 0..len {
                    let index = (state.cursor + i) % len;
                    if state.upstreams[index].healthy {
                        state.cursor = (index + 1) % len;
                        return Some(index);
                    }
                }
                None
            }
            Algorithm::LeastConnections => {
                let mut best: Option<usize> = None;

                for i in 0..len {
                    let index = (state.cursor + i) % len;
                    if !state.upstreams[index].healthy {
                        continue;
                    }
                    best = match best {
                        None => Some(index),
                        Some(current) if state.upstreams[index].active < state.upstreams[current].active => {
                            Some(index)
                        }
                        Some(current) => Some(current),
                    };
                }

                if let Some(index) = best {
                    state.cursor = (index + 1) % len;
                }

                best
            }
        }
    }
}

// LB
    // Algoritmo
    // Estado
        // Cursor (ultimo usado)
        // Upstreams
            // address
            // healthy
            // active
            // consecutive_failures

#[derive(Debug, Clone)]
pub struct UpstreamState {
    pub address: SocketAddr,
    pub healthy: bool,
    pub active: usize,
    pub consecutive_failures: usize,
}

#[derive(Debug)]
struct State { 
    upstreams: Vec<UpstreamState>, 
    cursor: usize 
}

#[derive(Debug, Clone)]
pub struct Balancer { 
    algorithm: Algorithm, 
    state: Arc<Mutex<State>> 
}

impl Balancer {
    pub fn new(algorithm: Algorithm, addresses: Vec<SocketAddr>) -> Self {
        let upstreams = addresses.into_iter().map(|address| UpstreamState {
            address, healthy: true, active: 0, consecutive_failures: 0,
        }).collect();
        Self { algorithm, state: Arc::new(Mutex::new(State { upstreams, cursor: 0 })) }
    }

    pub fn acquire(&self) -> Option<Lease> {
        let mut state = self.state.lock().unwrap();
        let index = self.algorithm.select(&mut state)?;

        let u = &mut state.upstreams[index];
        u.active += 1;
        let address = u.address;

        // self.record_probe(address, success, threshold);

        Some(Lease {
            state: Arc::clone(&self.state),
            index,
            address,
        })
    }

    pub fn snapshot(&self) -> Vec<UpstreamState> {
        self.state.lock().expect("balancer poisoned").upstreams.clone()
    }

    /// Passo 6: falhas consecutivas e recuperação.
    pub fn record_probe(&self, address: SocketAddr, success: bool, threshold: usize) {
        let mut state = self.state.lock().unwrap();
        
        if let Some(upstream) = state.upstreams.iter_mut().find(|u| u.address == address) {
            if success {
                upstream.consecutive_failures = 0;
                upstream.healthy = true;
            } else {
                upstream.consecutive_failures += 1;
                if upstream.consecutive_failures >= threshold {
                    upstream.healthy = false;
                }
            }
        }
    }
}

#[derive(Debug)]
pub struct Lease { 
    state: Arc<Mutex<State>>, 
    index: usize, 
    address: SocketAddr 
}

impl Lease { pub fn address(&self) -> SocketAddr { self.address } }

impl Drop for Lease {
    fn drop(&mut self) {
        let mut state = self.state.lock().unwrap();

        let u = &mut state.upstreams[self.index];

        u.active -= 1;
    }
}
