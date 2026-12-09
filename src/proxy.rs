use crate::{
    balance::Balancer,
    config::{Config, Mode},
    health,
    http::{self, BodyKind, Header, HttpError},
    pool::ThreadPool,
    tcp,
};
use std::{
    io::{self, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{Arc, atomic::AtomicBool},
};

pub fn serve(listener: TcpListener, config: Config) -> io::Result<()> {
    if config.upstreams.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "nenhum upstream configurado",
        ));
    }

    if config.workers == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "configure pelo menos um worker",
        ));
    }

    let pool = ThreadPool::new(config.workers, config.queue_capacity);

    let balancer = Balancer::new(
        config.algorithm,
        config.upstreams.clone(),
    );

    let stop = Arc::new(AtomicBool::new(false));

    let _health_thread = health::start(
        balancer.clone(),
        config.clone(),
        Arc::clone(&stop),
    );

    let config = Arc::new(config);

    loop {
        let (client, address) = match listener.accept() {
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };

        let config = Arc::clone(&config);
        let balancer = balancer.clone();

        let job = Box::new(move || {
            let Some(lease) = balancer.acquire() else {
                eprintln!("Nenhum upstream saudável disponível para ({address})");
                return;
            };

            let upstream = lease.address();

            let result = match config.mode {
                Mode::Http => forward_http(client, upstream, &config),
                Mode::Tcp => {
                    TcpStream::connect(upstream)
                        .and_then(|server| tcp::relay(client, server))
                }
            };

            if let Err(err) = result {
                eprintln!("Erro no proxy ({address}): {err}");
            }
        });

        drop(pool.try_execute(job));
    }
}

pub fn forward_http(
    mut client: TcpStream,
    upstream: SocketAddr,
    config: &Config,
) -> io::Result<()> {
    let peer = client.peer_addr()?;
    let mut reader = BufReader::new(client.try_clone()?);
    let limits = &config.limits;

    let mut request = match http::read_request_head(&mut reader, limits) {
        Ok(request) => request,
        Err(err) => {
            let status = match err {
                HttpError::HeaderTooLarge => "431 Request Header Fields Too Large",
                HttpError::BodyTooLarge => "413 Content Too Large",
                HttpError::Unsupported => "501 Not Implemented",
                HttpError::Io(err) => return Err(err),
                _ => "400 Bad Request",
            };
            return write_error(&mut client, status);
        }
    };

    if request.method == "CONNECT" {
        return write_error(&mut client, "501 Not Implemented");
    }

    if has_header(&request.headers, "expect") {
        return write_error(&mut client, "417 Expectation Failed");
    }

    prepare_headers(&mut request.headers, "HTTP/1.1", request.body, false);

    request.headers.retain(|header| {
        !has_name(header, "forwarded")
            && !has_name(header, "x-forwarded-for")
    });

    append_header(
        &mut request.headers,
        "X-Forwarded-For",
        peer.ip().to_string(),
    );

    let mut server = match TcpStream::connect(upstream) {
        Ok(server) => server,
        Err(_) => return write_error(&mut client, "502 Bad Gateway"),
    };

    if http::write_request_head(&mut server, &request).is_err() {
        return write_error(&mut client, "502 Bad Gateway");
    }

    // Passo 7: streaming do corpo da requisição.
    match http::copy_body(
        &mut reader,
        &mut server,
        request.body,
        limits,
    ) {
        Ok(_) => {}

        Err(HttpError::BodyTooLarge) => {
            return write_error(&mut client, "413 Content Too Large");
        }

        Err(HttpError::Io(err))
            if err.kind() == io::ErrorKind::UnexpectedEof =>
        {
            return write_error(&mut client, "400 Bad Request");
        }

        Err(HttpError::Io(err)) => return Err(err),

        Err(_) => {
            return write_error(&mut client, "400 Bad Request");
        }
    }

    let mut server = BufReader::new(server);

    let mut response = match http::read_response_head(
        &mut server,
        &request.method,
        limits,
    ) {
        Ok(response) if response.status >= 200 => response,
        _ => return write_error(&mut client, "502 Bad Gateway"),
    };

    let preserve_length =
        response.status == 304
            || (request.method == "HEAD" && response.status != 204);

    prepare_headers(
        &mut response.headers,
        &response.version,
        response.body,
        preserve_length,
    );

    http::write_response_head(&mut client, &response)?;

    // Passo 7: streaming do corpo da resposta.
    http::copy_body(
        &mut server,
        &mut client,
        response.body,
        limits,
    )
    .map_err(|err| match err {
        HttpError::Io(err) => err,

        HttpError::BodyTooLarge => io::Error::new(
            io::ErrorKind::InvalidData,
            "resposta excedeu o limite",
        ),

        _ => io::Error::new(
            io::ErrorKind::InvalidData,
            "erro ao encaminhar corpo da resposta",
        ),
    })?;

    Ok(())
}

fn prepare_headers(
    headers: &mut Vec<Header>,
    version: &str,
    body: BodyKind,
    preserve_length: bool,
) {
    let nominated: Vec<Vec<u8>> = headers
        .iter()
        .filter(|header| header.name.eq_ignore_ascii_case("connection"))
        .flat_map(|header| header.value.split(|&byte| byte == b','))
        .map(|name| http::trim_ows(name).to_ascii_lowercase())
        .collect();

    let hop_by_hop = [
        "connection",
        "keep-alive",
        "proxy-connection",
        "proxy-authenticate",
        "proxy-authorization",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
    ];

    headers.retain(|header| {
        !hop_by_hop
            .iter()
            .any(|name| header.name.eq_ignore_ascii_case(name))
            && !nominated
                .iter()
                .any(|name| header.name.as_bytes().eq_ignore_ascii_case(name))
            && (preserve_length
                || !header.name.eq_ignore_ascii_case("content-length"))
    });

    if let BodyKind::Length(length) = body {
        append_header(headers, "Content-Length", length.to_string());
    }

    append_header(
        headers,
        "Via",
        format!("{} redes-proxy", version.trim_start_matches("HTTP/")),
    );

    append_header(headers, "Connection", "close");
}

fn has_name(header: &Header, name: &str) -> bool {
    header.name.eq_ignore_ascii_case(name)
}

fn has_header(headers: &[Header], name: &str) -> bool {
    headers.iter().any(|header| has_name(header, name))
}

fn append_header(
    headers: &mut Vec<Header>,
    name: &str,
    value: impl Into<Vec<u8>>,
) {
    headers.push(Header {
        name: name.into(),
        value: value.into(),
    });
}

fn write_error(client: &mut TcpStream, status: &str) -> io::Result<()> {
    write!(
        client,
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
    )
}