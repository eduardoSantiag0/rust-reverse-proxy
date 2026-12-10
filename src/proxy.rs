use crate::{
    balance::Balancer,
    config::{Config, Mode},
    health,
    http::{self, BodyKind, Header, HttpError},
    logging::{AccessLog, write_access_log},
    pool::{ConnectionPool, ThreadPool},
    rate_limiter::RateLimiter,
    tcp,
};
use std::{
    io::{self, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{Arc, atomic::{AtomicBool, Ordering}},
    thread,
    time::{Duration, Instant},
};

pub fn serve(listener: TcpListener, config: Config) -> io::Result<()> {
    serve_inner(listener, config, None)
}

pub fn serve_until(
    listener: TcpListener,
    config: Config,
    stop: &AtomicBool,
) -> io::Result<()> {
    serve_inner(listener, config, Some(stop))
}

fn serve_inner(
    listener: TcpListener,
    config: Config,
    shutdown: Option<&AtomicBool>,
) -> io::Result<()> {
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

    let rate_limiter = if config.mode == Mode::Http && config.rate_limit_capacity > 0 {
        if config.rate_limit_refill_interval.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "rate_limit_refill_interval_ms deve ser maior que zero",
            ));
        }
        Some(RateLimiter::new(config.rate_limit_capacity, config.rate_limit_refill_interval))
    } else {
        None
    };

    let poll_shutdown = shutdown.is_some();
    if poll_shutdown {
        listener.set_nonblocking(true)?;
    }
    let pool = ThreadPool::new(config.workers, config.queue_capacity);
    let connections = if config.mode == Mode::Http && config.max_idle_per_upstream > 0 {
        Some(ConnectionPool::new(
            config.max_idle_per_upstream,
            config.upstream_idle_timeout,
        )?)
    } else {
        None
    };

    let balancer = Balancer::new(
        config.algorithm,
        config.upstreams.clone(),
    );

    let health_stop = Arc::new(AtomicBool::new(false));

    let health_thread = health::start(
        balancer.clone(),
        config.clone(),
        Arc::clone(&health_stop),
    );

    let config = Arc::new(config);

    let result = loop {
        if shutdown.is_some_and(|stop| stop.load(Ordering::Relaxed)) {
            break Ok(());
        }

        let (client, address) = match listener.accept() {
            Ok(connection) => connection,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) if poll_shutdown && err.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
                continue;
            }
            Err(err) => break Err(err),
        };
        if shutdown.is_some_and(|stop| stop.load(Ordering::Relaxed)) {
            break Ok(());
        }
        if poll_shutdown {
            if let Err(err) = client.set_nonblocking(false) {
                break Err(err);
            }
        }

        let config = Arc::clone(&config);
        let balancer = balancer.clone();
        let connections = connections.clone();
        let rate_limiter = rate_limiter.clone();

        let job = Box::new(move || {
            let start = Instant::now();
            let Some(lease) = balancer.acquire() else {
                let _ = write_access_log(&mut io::stderr().lock(), &AccessLog {
                    method: "-",
                    target: "-",
                    upstream: None,
                    status: None,
                    elapsed: start.elapsed(),
                    bytes_sent: 0,
                    error: Some("sem_upstream_saudavel"),
                });
                return;
            };

            let upstream = lease.address();

            let result = match config.mode {
                Mode::Http => {
                    forward_http_with_pool(
                        client, upstream, &config, connections.as_ref(), rate_limiter.as_ref(),
                    )
                }
                Mode::Tcp => {
                    let result = TcpStream::connect(upstream)
                        .and_then(|server| tcp::relay(client, server));
                    let _ = write_access_log(&mut io::stderr().lock(), &AccessLog {
                        method: "TCP",
                        target: "-",
                        upstream: Some(upstream),
                        status: None,
                        elapsed: start.elapsed(),
                        bytes_sent: 0,
                        error: result.as_ref().err().map(|_| "falha_tcp"),
                    });
                    result
                }
            };

            if let Err(err) = result {
                eprintln!("Erro no proxy ({address}): {err}");
            }
        });

        drop(pool.try_execute(job));
    };

    drop(listener);
    health_stop.store(true, Ordering::Relaxed);
    health_thread.thread().unpark();
    drop(pool);
    let _ = health_thread.join();
    result
}

pub fn forward_http(
    client: TcpStream,
    upstream: SocketAddr,
    config: &Config,
) -> io::Result<()> {
    forward_http_with_pool(client, upstream, config, None, None)
}

fn forward_http_with_pool(
    mut client: TcpStream,
    upstream: SocketAddr,
    config: &Config,
    connections: Option<&ConnectionPool>,
    rate_limiter: Option<&RateLimiter>,
) -> io::Result<()> {
    let start = Instant::now();
    let log = |method, target, status, bytes_sent, error| {
        let _ = write_access_log(&mut io::stderr().lock(), &AccessLog {
            method,
            target,
            upstream: Some(upstream),
            status,
            elapsed: start.elapsed(),
            bytes_sent,
            error,
        });
    };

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
                HttpError::Io(err) => {
                    log("-", "-", None, 0, Some("falha_leitura_requisicao"));
                    return Err(err);
                }
                _ => "400 Bad Request",
            };
            let result = write_error(&mut client, status);
            log("-", "-", status[..3].parse().ok().filter(|_| result.is_ok()), 0,
                Some(if result.is_ok() { "requisicao_rejeitada" } else { "falha_envio_resposta" }));
            return result;
        }
    };


    let method = request.method.as_str();
    let target = request.target.as_str();
    let target = if target.starts_with('/') || target == "*" {
        target
    } else {
        "-"
    };
    let reject = |client: &mut TcpStream, status: &str, error| {
        let result = write_error(client, status);
        let code = status[..3].parse().ok().filter(|_| result.is_ok());
        let error = if result.is_ok() { error } else { "falha_envio_resposta" };
        log(method, target, code, 0, Some(error));
        result
    };

    if rate_limiter.is_some_and(|limiter| !limiter.allow(peer.ip())) {
        return reject(&mut client, "429 Too Many Requests", "limite_requisicoes");
    }

    if request.method == "CONNECT" {
        return reject(&mut client, "501 Not Implemented", "metodo_nao_suportado");
    }

    if has_header(&request.headers, "expect") {
        return reject(&mut client, "417 Expectation Failed", "expect_nao_suportado");
    }

    prepare_headers(&mut request.headers, "HTTP/1.1", request.body, false);
    if connections.is_none() {
        append_header(&mut request.headers, "Connection", "close");
    }

    request.headers.retain(|header| {
        !has_name(header, "forwarded")
            && !has_name(header, "x-forwarded-for")
    });

    append_header(
        &mut request.headers,
        "X-Forwarded-For",
        peer.ip().to_string(),
    );

    let mut server = match connections.and_then(|pool| pool.take(upstream)).map_or_else(
        || {
            let stream = TcpStream::connect_timeout(&upstream, config.connect_timeout)?;
            stream.set_read_timeout(Some(config.read_timeout))?;
            stream.set_write_timeout(Some(config.write_timeout))?;
            stream.set_nodelay(true)?;
            Ok::<_, io::Error>(stream)
        },
        Ok,
    ) {
        Ok(server) => server,
        Err(_) => return reject(&mut client, "502 Bad Gateway", "falha_comunicacao_upstream"),
    };

    if http::write_request_head(&mut server, &request).is_err() {
        return reject(&mut client, "502 Bad Gateway", "falha_comunicacao_upstream");
    }

    match http::copy_body(
        &mut reader,
        &mut server,
        request.body,
        limits,
    ) {
        Ok(_) => {}

        Err(HttpError::BodyTooLarge) => {
            return reject(&mut client, "413 Content Too Large", "corpo_excede_limite");
        }

        Err(HttpError::Io(err))
            if err.kind() == io::ErrorKind::UnexpectedEof =>
        {
            return reject(&mut client, "400 Bad Request", "corpo_invalido");
        }

        Err(HttpError::Io(err)) => {
            log(method, target, None, 0, Some("falha_transferencia_requisicao"));
            return Err(err);
        }

        Err(_) => {
            return reject(&mut client, "400 Bad Request", "corpo_invalido");
        }
    }

    let mut server = BufReader::new(server);

    let mut response = match http::read_response_head(
        &mut server,
        &request.method,
        limits,
    ) {
        Ok(response) if response.status >= 200 => response,
        _ => return reject(&mut client, "502 Bad Gateway", "falha_comunicacao_upstream"),
    };

    let preserve_length =
        response.status == 304
            || (request.method == "HEAD" && response.status != 204);

    let reusable = response.version == "HTTP/1.1"
        && matches!(response.body, BodyKind::None | BodyKind::Length(_))
        && !response.headers.iter()
            .filter(|header| has_name(header, "connection"))
            .flat_map(|header| header.value.split(|&byte| byte == b','))
            .any(|token| http::trim_ows(token).eq_ignore_ascii_case(b"close"));

    prepare_headers(
        &mut response.headers,
        &response.version,
        response.body,
        preserve_length,
    );
    append_header(&mut response.headers, "Connection", "close");

    if let Err(err) = http::write_response_head(&mut client, &response) {
        log(method, target, None, 0, Some("falha_envio_resposta"));
        return Err(err);
    }

    // Passo 7: streaming do corpo da resposta.
    let result = http::copy_body(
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
    });
    log(
        method,
        target,
        Some(response.status),
        result.as_ref().copied().unwrap_or(0),
        result.as_ref().err().map(|_| "falha_transferencia_resposta"),
    );
    if reusable && result.is_ok() && server.buffer().is_empty() {
        if let Some(pool) = connections {
            pool.put(upstream, server.into_inner());
        }
    }
    result.map(|_| ())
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
