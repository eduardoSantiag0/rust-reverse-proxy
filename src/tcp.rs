use std::{
    io,
    net::{Shutdown, TcpStream},
    thread,
};

fn transfer(mut source: TcpStream, mut destination: TcpStream) -> io::Result<()> {
    io::copy(&mut source, &mut destination)?;
    destination.shutdown(Shutdown::Write)
}

/// Passo 1: transfere bytes nos dois sentidos, preservando half-close.
pub fn relay(client: TcpStream, upstream: TcpStream) -> io::Result<()> {
    let client_clone = client.try_clone()?;
    let server_clone = upstream.try_clone()?;

    thread::scope(|s| {
        let client_to_server = s.spawn(move || transfer(client_clone, server_clone));
        let server_to_client = s.spawn(move || transfer(upstream, client));

        client_to_server.join().unwrap()?;
        server_to_client.join().unwrap()?;

        Ok(())
    })
}
