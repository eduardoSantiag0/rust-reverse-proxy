use std::fmt;
use std::io::{self, BufRead, Read};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    None,
    Length(u64),
    UntilEof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub name: String,
    pub value: Vec<u8>,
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
pub struct Limits {
    pub max_header_bytes: usize,
    pub max_body_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_header_bytes: 16 * 1024,
            max_body_bytes: 4 * 1024 * 1024 * 1024,
        }
    }
}

#[derive(Debug)]
pub enum HttpError {
    Io(io::Error),
    Malformed,
    HeaderTooLarge,
    BodyTooLarge,
    Unsupported,
    Incomplete,
    BadRequest,
}
impl From<io::Error> for HttpError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

pub fn read_http_line<R: BufRead>(
    reader: &mut R,
    buffer: &mut Vec<u8>,
    remaining: &mut usize,
) -> Result<(), HttpError> {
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

pub fn trim_ows(mut bytes: &[u8]) -> &[u8] {
    while matches!(bytes.first(), Some(b' ' | b'\t')) {
        bytes = &bytes[1..];
    }

    while matches!(bytes.last(), Some(b' ' | b'\t')) {
        bytes = &bytes[..bytes.len() - 1];
    }

    bytes
}

pub fn is_field_value(bytes: &[u8]) -> bool {
    bytes.iter().copied().all(|b| {
        matches!(
            b,
            b'\t' | b' ' | 0x21..=0x7E | 0x80..=0xFF
        )
    })
}

pub fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

pub fn is_token(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes.iter().copied().all(is_tchar)
}

pub fn parse_header(line: &[u8]) -> Result<Header, HttpError> {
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

pub fn validate_host(headers: &[Header]) -> Result<(), HttpError> {
    // Buscar qual tem Host e colocar em um vetor
    let mut host_headers = headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case("host"));

    let host = match host_headers.next() {
        Some(h) => h,
        None => return Err(HttpError::Malformed),
    };

    if host_headers.next().is_some() {
        return Err(HttpError::Malformed);
    }

    // 4. Converte bytes para str (Host não pode ter bytes não-UTF8/não-ASCII)
    let value = std::str::from_utf8(&host.value).map_err(|_| HttpError::BadRequest)?;

    // 5. Valida a sintaxe (exemplo usando uma função bool auxiliar)
    if value.is_empty() {
        return Err(HttpError::BadRequest);
    }

    Ok(())
}


