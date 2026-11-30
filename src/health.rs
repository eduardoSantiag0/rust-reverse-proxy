use crate::{balance::Balancer, config::Config};
use std::{net::SocketAddr, sync::{Arc, atomic::AtomicBool}, thread::JoinHandle};

/// Passo 6: GET de saúde com timeouts; 2xx é sucesso.
pub fn probe(_address: SocketAddr, _config: &Config) -> bool { todo!("Passo 6: health probe") }

/// Passo 6: ciclo periódico independente dos workers HTTP.
/// A flag stop permite terminar o ciclo nos testes e no encerramento do programa.
pub fn start(_balancer: Balancer, _config: Config, _stop: Arc<AtomicBool>) -> JoinHandle<()> {
    todo!("Passo 6: active health checking")
}
