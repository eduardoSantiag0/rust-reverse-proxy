use crate::{balance::Algorithm, http::Limits};
use std::{net::SocketAddr, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode { Tcp, Http }

#[derive(Debug, Clone)]
pub struct Config {
    pub mode: Mode,
    pub listen: SocketAddr,
    pub upstreams: Vec<SocketAddr>,
    pub algorithm: Algorithm,
    pub workers: usize,
    pub queue_capacity: usize,
    pub health_path: String,
    pub health_interval: Duration,
    pub health_failures: usize,
    pub connect_timeout: Duration,
    pub read_timeout: Duration,
    pub write_timeout: Duration,
    pub limits: Limits,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            mode: Mode::Http, listen: "127.0.0.1:8080".parse().unwrap(),
            upstreams: vec!["127.0.0.1:9001".parse().unwrap()], algorithm: Algorithm::RoundRobin,
            workers: 8, queue_capacity: 32, health_path: "/health".into(),
            health_interval: Duration::from_secs(2), health_failures: 2,
            connect_timeout: Duration::from_secs(2), read_timeout: Duration::from_secs(10),
            write_timeout: Duration::from_secs(10), limits: Limits::default(),
        }
    }
}
impl Config {
    /// Passo 8: formato key=value conforme proxy.conf; chaves ausentes usam defaults.
    pub fn parse(_text: &str) -> Result<Self, String> { todo!("Passo 8: carregar configuração") }
    pub fn validate(&self) -> Result<(), String> { todo!("Passo 8: validar configuração") }
}
