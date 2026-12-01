use std::{io, thread, net::TcpStream};
use std::io::{Read, Write};
use std::net::Shutdown;

fn transfer(
    mut source: TcpStream,
    mut destination: TcpStream,
) -> io::Result<()> {

    let mut buffer = [0u8; 4096];

    loop {
        let n = destination.read(&mut buffer)?;

        if n == 0 {
            break;
        }

        source.write_all(&buffer[..n])?;

    }
    source.shutdown(Shutdown::Write);

    let mut response = Vec::new();
    source.read_to_end(&mut response);

    Ok::<(), io::Error>(())
}


/// Passo 1: transfere bytes nos dois sentidos, preservando half-close.
pub fn relay(
    client: TcpStream,
    upstream: TcpStream,
) -> io::Result<()> {

    let client_clone = client.try_clone()?;
    let server_clone = upstream.try_clone()?;

    thread::scope(|s| {
        let client_to_server = s.spawn(move || {
            transfer(client_clone, server_clone)
        });

        let server_to_client = s.spawn(move || {
            transfer(upstream, client)
        });

        client_to_server.join().unwrap()?;
        server_to_client.join().unwrap()?;

        Ok(())
    })
}

