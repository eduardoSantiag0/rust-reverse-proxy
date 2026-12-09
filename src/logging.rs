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

pub fn write_access_log<W: Write>(out: &mut W, event: &AccessLog<'_>) -> io::Result<()> {
    let clean_target = event
        .target
        .split_once('?')
        .map_or(event.target, |(path, _)| path);

    let upstream = event
        .upstream
        .map_or_else(|| "-".to_string(), |addr| addr.to_string());

    let status = event
        .status
        .map_or_else(|| "-".to_string(), |code| code.to_string());

    let error = event.error.unwrap_or("-");

    writeln!(
        out,
        "{} {} upstream={} status={} elapsed_ms={} bytes={} error={}",
        event.method,
        clean_target,
        upstream,
        status,
        event.elapsed.as_millis(),
        event.bytes_sent,
        error
    )
}
