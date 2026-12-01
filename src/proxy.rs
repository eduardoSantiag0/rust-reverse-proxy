use crate::config::Config;
use std::{io, net::{SocketAddr, TcpListener, TcpStream}, thread};
use crate::tcp;

/// Passos 1, 3–6, 8: laço de aceitação; integre os módulos conforme avançar.

// Cliente -> Proxy -> Main -> proxy.serve -> Criar uma conexão -> TCP Relay vai cuidar de manter essa conexão

pub fn serve(listener: TcpListener, config: Config) -> io::Result<()> {
    let upstream_addr = config.upstreams[0];

    loop {
        let (client, address) = listener.accept()?;
        println!("Cliente conectado: {}", address);

        thread::spawn(move || {
            match TcpStream::connect(upstream_addr) {
                Ok(upstream) => {
                    println!("Upstream conectado para {}!", address);

                    if let Err(e) = tcp::relay(client, upstream) {
                        eprintln!("Relay encerrado com erro ({}): {}", address, e);
                    }

                    forward_http(client, address, &config);
                }
                Err(error) => {
                    eprintln!("Erro ao conectar ao upstream ({}): {}", address, error);
                }
            }
        });
    }
}
/// Passo 3: processe uma requisição HTTP, usando o endereço de upstream fornecido.
/// Passo 6: trate falhas e timeouts. Passo 7: realize streaming.
pub fn forward_http(_client: TcpStream, _upstream: SocketAddr, _config: &Config) -> io::Result<()> {
    todo!("Passo 3: reverse proxy HTTP")
}
