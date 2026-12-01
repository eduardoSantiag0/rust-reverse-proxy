use std::io::{self, BufRead, Read, Write};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    None,
    Length(u64),
    UntilEof
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub name: String,
    pub value: Vec<u8>
}
impl fmt::Display for Header {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, String::from_utf8_lossy(&self.value))
    }
}


#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestHead {
    pub method: String,
    pub target: String,
    pub version: String,
    pub headers: Vec<Header>,
    pub body: BodyKind,
}

impl RequestHead {
    pub fn new(
        method: String,
        target: String,
        version: String,
        headers: Vec<Header>,
        body: BodyKind,
    ) -> Self {
        Self {
            method,
            target,
            version,
            headers,
            body,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseHead {
    pub version: String,
    pub status: u16,
    pub headers: Vec<Header>,
    pub body: BodyKind,
}

#[derive(Debug, Clone, Copy)]
pub struct Limits { pub max_header_bytes: usize, pub max_body_bytes: u64 }

impl Default for Limits {
    fn default() -> Self { Self { max_header_bytes: 16 * 1024, max_body_bytes: 4 * 1024 * 1024 * 1024 } }
}

#[derive(Debug)]
pub enum HttpError { Io(io::Error), Malformed, HeaderTooLarge, BodyTooLarge, Unsupported, Incomplete, BadRequest }
impl From<io::Error> for HttpError {
    fn from(err: io::Error) -> Self { Self::Io(err) }
}


fn read_http_line<R: BufRead>(
    reader: &mut R,
    buffer: &mut Vec<u8>,
    remaining: &mut usize,
) -> Result<(), HttpError>
{
    buffer.clear();

    let n = reader
        .by_ref()
        .take(remaining.saturating_add(1) as u64)
        .read_until(b'\n', buffer)?;

    if n > *remaining {
        return Err(HttpError::HeaderTooLarge);
    }

    if n == 0 || !buffer.ends_with(b"\n") {
        return Err(HttpError::Incomplete);
    }

    if !buffer.ends_with(b"\r\n") {
        return Err(HttpError::Malformed);
    }

    *remaining -= n;

    // Remove CRLF.
    buffer.truncate(buffer.len() - 2);

    Ok(())
}

fn trim_ows(mut bytes: &[u8]) -> &[u8] {
    while matches!(bytes.first(), Some(b' ' | b'\t')) {
        bytes = &bytes[1..];
    }

    while matches!(bytes.last(), Some(b' ' | b'\t')) {
        bytes = &bytes[..bytes.len() - 1];
    }

    bytes
}

fn is_field_value(bytes: &[u8]) -> bool {
    bytes.iter().copied().all(|b| {
        matches!(
            b,
            b'\t' | b' ' | 0x21..=0x7E | 0x80..=0xFF
        )
    })
}

fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#' | b'$' | b'%' | b'&' |
            b'\'' | b'*' | b'+' | b'-' | b'.' |
            b'^' | b'_' | b'`' | b'|' | b'~'
        )
}

fn is_token(bytes: &[u8]) -> bool {
    !bytes.is_empty()
        && bytes.iter().copied().all(is_tchar)
}

fn parse_header(line: &[u8]) -> Result<Header, HttpError> {
    let colon = line
        .iter()
        .position(|&b| b == b':')
        .ok_or(HttpError::Malformed)?;

    let name = &line[..colon];
    let value = trim_ows(&line[colon + 1..]);

    if !is_token(name) || !is_field_value(value) {
        return Err(HttpError::Malformed);
    }

    Ok(Header {
        name: std::str::from_utf8(name)
            .map_err(|_| HttpError::Malformed)?
            .to_ascii_lowercase(),

        value: value.to_vec(),
    })
}

fn parse_request_line(
    line: &[u8],
) -> Result<(String, String, String), HttpError> {
    let mut parts = line.split(|&b| b == b' ');

    let method = parts.next().ok_or(HttpError::Malformed)?;
    let target = parts.next().ok_or(HttpError::Malformed)?;
    let version = parts.next().ok_or(HttpError::Malformed)?;

    if parts.next().is_some() {
        return Err(HttpError::Malformed);
    }

    if !is_token(method) {
        return Err(HttpError::Malformed);
    }

    if target.is_empty()
        || !target.iter().all(|b| b.is_ascii_graphic())
    {
        return Err(HttpError::Malformed);
    }

    if version != b"HTTP/1.1" {
        return Err(HttpError::Malformed);
    }

    let to_string = |bytes: &[u8]| {
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| HttpError::Malformed)
    };

    Ok((
        to_string(method)?,
        to_string(target)?,
        to_string(version)?,
    ))
}

fn validate_host(headers: &[Header]) -> Result<(), HttpError>{

    // Buscar qual tem Host e colocar em um vetor
    let mut host_headers = headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case("host"));

    let host = match host_headers.next() {
        Some(h) => h,
        None => return Err(HttpError::Malformed)
    };

    if host_headers.next().is_some() {
        return Err(HttpError::Malformed);
    }

    // 4. Converte bytes para str (Host não pode ter bytes não-UTF8/não-ASCII)
    let value = std::str::from_utf8(&host.value)
        .map_err(|_| HttpError::BadRequest)?;

    // 5. Valida a sintaxe (exemplo usando uma função bool auxiliar)
    if value.is_empty() {
        return Err(HttpError::BadRequest);
    }

    Ok(())
}


fn resolve_request_framing(
    headers: &[Header],
    limits: &Limits,
) -> Result<BodyKind, HttpError> {
    let mut content_lengths = headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case("content-length"));

    let has_transfer_encoding = headers
        .iter()
        .any(|h| h.name.eq_ignore_ascii_case("transfer-encoding"));

    let content_length = content_lengths.next();

    // Reject conflicting framing headers.
    if has_transfer_encoding && content_length.is_some() {
        return Err(HttpError::BadRequest);
    }

    // Transfer-Encoding is not supported yet.
    if has_transfer_encoding {
        return Err(HttpError::Unsupported);
    }

    // No Content-Length means no request body.
    let Some(header) = content_length else {
        return Ok(BodyKind::None);
    };

    // Reject duplicate Content-Length headers.
    if content_lengths.next().is_some() {
        return Err(HttpError::BadRequest);
    }

    let value = trim_ows(&header.value);

    // Content-Length must contain only decimal digits.
    if value.is_empty() || !value.iter().all(|b| b.is_ascii_digit()) {
        return Err(HttpError::BadRequest);
    }

    let length = std::str::from_utf8(value)
        .map_err(|_| HttpError::Malformed)?
        .parse::<u64>()
        .map_err(|_| HttpError::BodyTooLarge)?;

    if length > limits.max_body_bytes {
        return Err(HttpError::BodyTooLarge);
    }

    Ok(BodyKind::Length(length))
}



/// Passo 2: leia apenas os cabeçalhos; mantenha o corpo no leitor original.
pub fn read_request_head<R: BufRead>(
    reader: &mut R,
    limits: &Limits,
) -> Result<RequestHead, HttpError> {
    let mut remaining = limits.max_header_bytes;
    let mut line_buf = Vec::new();

    // 1. Request line.
    read_http_line(
        reader,
        &mut line_buf,
        &mut remaining,
    )?;

    let (method, target, version) =
        parse_request_line(&line_buf)?;

    // 2. Headers.
    let mut headers: Vec<Header> = Vec::new();

    loop {
        read_http_line(
            reader,
            &mut line_buf,
            &mut remaining,
        )?;

        if line_buf.is_empty() {
            break;
        }

        headers.push(parse_header(&line_buf)?);
    }

    // 3. Próximas funcionalidades:
    // host: localhost
    // content-length: 4

    validate_host(&headers)?;

    let body = resolve_request_framing(&headers, limits)?;

    Ok(RequestHead {
        method,
        target,
        version,
        headers,
        body,
    })

}

// pub version: String,
// pub status: u16,
// pub headers: Vec<Header>,
// pub body: BodyKind,



// Version, Status + Reason
// Parse até o primeira quebra de linha

fn parse_response_line(
    line: &[u8],
) -> Result<(String, String, String), HttpError> {
    let mut parts = line.split(|&b| b == b' ');

    let method = parts.next().ok_or(HttpError::Malformed)?;
    let target = parts.next().ok_or(HttpError::Malformed)?;
    let version = parts.next().ok_or(HttpError::Malformed)?;

    if parts.next().is_some() {
        return Err(HttpError::Malformed);
    }

    if !is_token(method) {
        return Err(HttpError::Malformed);
    }

    if target.is_empty()
        || !target.iter().all(|b| b.is_ascii_graphic())
    {
        return Err(HttpError::Malformed);
    }

    if version != b"HTTP/1.1" {
        return Err(HttpError::Malformed);
    }

    let to_string = |bytes: &[u8]| {
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| HttpError::Malformed)
    };

    Ok((
        to_string(method)?,
        to_string(target)?,
        to_string(version)?,
    ))
}

/// Passo 3: o método original é necessário para decidir o framing da resposta.
pub fn read_response_head<R: BufRead>(
    reader: &mut R,
    method: &str,
    limits: &Limits
) -> Result<ResponseHead, HttpError>
{
    let mut remaining = limits.max_header_bytes;
    let mut line_buf = Vec::new();

    // 1. Request line.
    read_http_line(
        reader,
        &mut line_buf,
        &mut remaining,
    )?;

    todo!("Passo 3: parsing de respostas")

}


/// Passo 7: copie apenas o corpo, respeitando o limite inclusive em UntilEof.
pub fn copy_body<R: Read, W: Write>(_reader: &mut R, _writer: &mut W, _body: BodyKind, _limits: &Limits) -> Result<u64, HttpError> {
    todo!("Passo 7: streaming")
}
