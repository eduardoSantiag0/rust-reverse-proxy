use std::io::{self, BufRead, Write};

use super::{
    is_token, parse_header, read_http_line, trim_ows, validate_host, BodyKind, Header, HttpError,
    Limits, RequestHead,
};

pub fn parse_request_line(line: &[u8]) -> Result<(String, String, String), HttpError> {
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

    if target.is_empty() || !target.iter().all(|b| b.is_ascii_graphic()) {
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

    Ok((to_string(method)?, to_string(target)?, to_string(version)?))
}

pub fn resolve_request_framing(headers: &[Header], limits: &Limits) -> Result<BodyKind, HttpError> {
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
    read_http_line(reader, &mut line_buf, &mut remaining)?;

    let (method, target, version) = parse_request_line(&line_buf)?;

    // 2. Headers.
    let mut headers: Vec<Header> = Vec::new();

    loop {
        read_http_line(reader, &mut line_buf, &mut remaining)?;

        if line_buf.is_empty() {
            break;
        }

        headers.push(parse_header(&line_buf)?);
    }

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



pub fn write_request_head<W: Write>(writer: &mut W, request: &RequestHead) -> io::Result<()> {
    write!(
        writer,
        "{} {} {}\r\n",
        request.method, request.target, request.version
    )?;

    for header in &request.headers {
        write!(writer, "{}: ", header.name)?;
        writer.write_all(&header.value)?;
        writer.write_all(b"\r\n")?;
    }

    writer.write_all(b"\r\n")?;

    Ok(())
}
