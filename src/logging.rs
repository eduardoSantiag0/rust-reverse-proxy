use std::{io::{self, Write}, net::SocketAddr, time::Duration};

pub struct AccessLog<'a> {
    pub method: &'a str,
    pub target: &'a str,
    pub upstream: Option<SocketAddr>,
    pub status: Option<u16>,
    pub elapsed: Duration,
    pub bytes_sent: u64,
    pub error: Option<&'a str>,
}

/// Passo 8: uma linha por evento, sem query string ou dados sensíveis.
pub fn write_access_log<W: Write>(_out: &mut W, _event: &AccessLog<'_>) -> io::Result<()> {
    todo!("Passo 8: logs")
}
