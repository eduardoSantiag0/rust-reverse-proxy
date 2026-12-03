use std::io::{self, BufRead, Write};

use super::{
    is_field_value, parse_header, read_http_line, resolve_request_framing, BodyKind, Header,
    HttpError, Limits, ResponseHead,
};

pub fn parse_response_line(line: &[u8]) -> Result<(String, u16), HttpError> {
    let mut parts = line.splitn(3, |&byte| byte == b' ');
    let version = match parts.next() {
        Some(b"HTTP/1.0") => "HTTP/1.0",
        Some(b"HTTP/1.1") => "HTTP/1.1",
        _ => return Err(HttpError::Malformed),
    };
    let status = parts.next().ok_or(HttpError::Malformed)?;
    if status.len() != 3 || !status.iter().all(u8::is_ascii_digit) {
        return Err(HttpError::Malformed);
    }
    if !is_field_value(parts.next().ok_or(HttpError::Malformed)?) {
        return Err(HttpError::Malformed);
    }
    let status = status
        .iter()
        .fold(0, |value, digit| value * 10 + u16::from(digit - b'0'));
    if !(100..=599).contains(&status) {
        return Err(HttpError::Malformed);
    }
    Ok((version.into(), status))
}

/// Passo 3: o método original é necessário para decidir o framing da resposta.
pub fn read_response_head<R: BufRead>(
    reader: &mut R,
    request_method: &str,
    limits: &Limits,
) -> Result<ResponseHead, HttpError> {
    let mut remaining = limits.max_header_bytes;
    let mut line_buf = Vec::new();

    read_http_line(reader, &mut line_buf, &mut remaining)?;

    let (version, status) = parse_response_line(&line_buf)?;

    let mut headers: Vec<Header> = Vec::new();

    loop {
        read_http_line(reader, &mut line_buf, &mut remaining)?;

        if line_buf.is_empty() {
            break;
        }

        headers.push(parse_header(&line_buf)?);
    }

    let body = resolve_response_framing(&headers, limits, request_method, status)?;

    Ok(ResponseHead {
        version,
        status,
        headers,
        body,
    })
}

pub fn resolve_response_framing(
    headers: &[Header],
    limits: &Limits,
    method: &str,
    status: u16,
) -> Result<BodyKind, HttpError> {
    if method == "HEAD" || (100..200).contains(&status) || status == 204 || status == 304 {
        return Ok(BodyKind::None);
    }

    if method == "CONNECT" && (200..300).contains(&status) {
        return Err(HttpError::Unsupported);
    }

    match resolve_request_framing(headers, limits)? {
        BodyKind::None => Ok(BodyKind::UntilEof),
        body => Ok(body),
    }
}

pub fn write_response_head<W: Write>(writer: &mut W, response: &ResponseHead) -> io::Result<()> {
    write!(writer, "{} {} \r\n", response.version, response.status)?;

    for header in &response.headers {
        write!(writer, "{}: ", header.name)?;
        writer.write_all(&header.value)?;
        writer.write_all(b"\r\n")?;
    }

    writer.write_all(b"\r\n")?;

    Ok(())
}
