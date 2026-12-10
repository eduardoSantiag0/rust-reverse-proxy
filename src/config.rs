use crate::{balance::Algorithm, http::Limits};
use std::{net::SocketAddr, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Tcp,
    Http,
}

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
    pub max_idle_per_upstream: usize,
    pub upstream_idle_timeout: Duration,
    pub limits: Limits,
    pub rate_limit_capacity: usize,
    pub rate_limit_refill_interval: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: Mode::Http,
            listen: "127.0.0.1:8080".parse().unwrap(),
            upstreams: vec!["127.0.0.1:9001".parse().unwrap()],
            algorithm: Algorithm::RoundRobin,

            workers: 8,
            queue_capacity: 32,

            health_path: "/health".into(),
            health_interval: Duration::from_secs(2),
            health_failures: 2,

            connect_timeout: Duration::from_secs(2),
            read_timeout: Duration::from_secs(10),
            write_timeout: Duration::from_secs(10),
            max_idle_per_upstream: 8,
            upstream_idle_timeout: Duration::from_secs(30),

            limits: Limits::default(),
            rate_limit_capacity: 0,
            rate_limit_refill_interval: Duration::from_millis(100),
        }
    }
}

impl Config {
    /// Passo 8: formato key=value conforme proxy.conf;
    /// chaves ausentes usam defaults.
    pub fn parse(input: &str) -> Result<Self, String> {
        let mut config = Self::default();

        for line in input.lines() {
            let line = line.trim();

            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            let (key, value) = line
                .split_once('=')
                .ok_or("configuração inválida")?;

            let key = key.trim();
            let value = value.trim();

            match key {
                "mode" => {
                    config.mode = match value {
                        "http" => Mode::Http,
                        "tcp" => Mode::Tcp,
                        _ => return Err("modo inválido".to_owned()),
                    };
                }

                "listen" => {
                    config.listen = value
                        .parse::<SocketAddr>()
                        .map_err(|_| "listen inválido")?;
                }

                "upstreams" => {
                    config.upstreams = value
                        .split(',')
                        .map(|address| {
                            address.trim().parse::<SocketAddr>()
                        })
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(|_| "upstreams inválidos")?;
                }

                "algorithm" => {
                    config.algorithm = match value {
                        "round_robin" => Algorithm::RoundRobin,
                        "least_connections" => Algorithm::LeastConnections,
                        _ => return Err("algoritmo inválido".to_owned()),
                    };
                }

                "workers" => {
                    config.workers = value
                        .parse::<usize>()
                        .map_err(|_| "workers inválido")?;
                }

                "queue_capacity" => {
                    config.queue_capacity = value
                        .parse::<usize>()
                        .map_err(|_| "queue_capacity inválido")?;
                }

                "health_path" => {
                    config.health_path = value.to_owned();
                }

                "health_interval_ms" => {
                    config.health_interval = Duration::from_millis(
                        value
                            .parse::<u64>()
                            .map_err(|_| "health_interval_ms inválido")?,
                    );
                }

                "health_failures" => {
                    config.health_failures = value
                        .parse::<usize>()
                        .map_err(|_| "health_failures inválido")?;
                }

                "connect_timeout_ms" => {
                    config.connect_timeout = Duration::from_millis(
                        value
                            .parse::<u64>()
                            .map_err(|_| "connect_timeout_ms inválido")?,
                    );
                }

                "read_timeout_ms" => {
                    config.read_timeout = Duration::from_millis(
                        value
                            .parse::<u64>()
                            .map_err(|_| "read_timeout_ms inválido")?,
                    );
                }

                "write_timeout_ms" => {
                    config.write_timeout = Duration::from_millis(
                        value
                            .parse::<u64>()
                            .map_err(|_| "write_timeout_ms inválido")?,
                    );
                }

                "max_idle_per_upstream" => {
                    config.max_idle_per_upstream = value
                        .parse()
                        .map_err(|_| "max_idle_per_upstream inválido")?;
                }

                "upstream_idle_timeout_ms" => {
                    config.upstream_idle_timeout = Duration::from_millis(
                        value.parse().map_err(|_| "upstream_idle_timeout_ms inválido")?,
                    );
                }

                "max_header_bytes" => {
                    config.limits.max_header_bytes = value
                        .parse()
                        .map_err(|_| "max_header_bytes inválido")?;
                }

                "max_body_bytes" => {
                    config.limits.max_body_bytes = value
                        .parse()
                        .map_err(|_| "max_body_bytes inválido")?;
                }

                "rate_limit_capacity" => {
                    config.rate_limit_capacity = value.parse()
                        .map_err(|_| "rate_limit_capacity inválido")?;
                }

                "rate_limit_refill_interval_ms" => {
                    config.rate_limit_refill_interval = Duration::from_millis(
                        value.parse().map_err(|_| "rate_limit_refill_interval_ms inválido")?,
                    );
                }

                _ => return Err(format!("chave desconhecida: {key}")),
            }
        }

        Ok(config)
    }

    pub fn validate(&self) -> Result<(), String> {
        // Concorrência
        if self.workers == 0 {
            return Err("workers deve ser maior que zero".to_owned());
        }

        if self.queue_capacity == 0 {
            return Err(
                "queue_capacity deve ser maior que zero".to_owned()
            );
        }

        // Upstreams
        if self.upstreams.is_empty() {
            return Err("nenhum upstream configurado".to_owned());
        }

        for upstream in &self.upstreams {
            if upstream.port() == 0 {
                return Err("porta do upstream inválida".to_owned());
            }
        }

        // Health check
        if self.health_interval.is_zero() {
            return Err(
                "health_interval deve ser maior que zero".to_owned()
            );
        }

        if self.health_failures == 0 {
            return Err(
                "health_failures deve ser maior que zero".to_owned()
            );
        }

        if !self.health_path.starts_with('/')
            || self.health_path.chars().any(|c| {
                c.is_whitespace() || c.is_control()
            })
        {
            return Err("health_path inválido".to_owned());
        }

        // Timeouts
        if self.connect_timeout.is_zero() {
            return Err("connect_timeout inválido".to_owned());
        }

        if self.read_timeout.is_zero() {
            return Err("read_timeout inválido".to_owned());
        }

        if self.write_timeout.is_zero() {
            return Err("write_timeout inválido".to_owned());
        }

        if self.max_idle_per_upstream > 0 && self.upstream_idle_timeout.is_zero() {
            return Err("upstream_idle_timeout inválido".to_owned());
        }

        if self.mode == Mode::Http && self.rate_limit_capacity > 0
            && self.rate_limit_refill_interval.is_zero()
        {
            return Err("rate_limit_refill_interval_ms deve ser maior que zero".to_owned());
        }

        // Limites HTTP
        if self.limits.max_header_bytes == 0 {
            return Err(
                "max_header_bytes deve ser maior que zero".to_owned()
            );
        }

        if self.limits.max_body_bytes == 0 {
            return Err(
                "max_body_bytes deve ser maior que zero".to_owned()
            );
        }

        Ok(())
    }
}
