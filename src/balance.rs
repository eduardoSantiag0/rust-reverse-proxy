use std::{net::SocketAddr, sync::{Arc, Mutex}};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm { RoundRobin, LeastConnections }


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

    /// Passo 5: seleção e reserva devem ser atômicas em relação a outras threads.
    pub fn acquire(&self) -> Option<Lease> { 
        todo!("Passo 5: selecionar upstream") 
    }

    pub fn snapshot(&self) -> Vec<UpstreamState> {
        self.state.lock().expect("balancer poisoned").upstreams.clone()
    }

    /// Passo 6: falhas consecutivas e recuperação.
    pub fn record_probe(&self, _address: SocketAddr, _success: bool, _threshold: usize) {
        todo!("Passo 6: atualizar estado de saúde")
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
        /* TODO Passo 5: liberar a reserva inclusive em caminhos de erro. */ 

    }
}
