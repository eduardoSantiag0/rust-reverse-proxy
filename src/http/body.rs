use std::io::{self, Read, Write};

use super::{BodyKind, HttpError, Limits};

pub fn copy_body<R: Read, W: Write>(
    reader: &mut R,
    writer: &mut W,
    body: BodyKind,
    limits: &Limits,
) -> Result<u64, HttpError> {
    let mut buffer = [0u8; 8192];
    let mut total = 0u64;

    let (limit, exact) = match body {
        BodyKind::None => return Ok(0),

        BodyKind::Length(length) => {
            if length > limits.max_body_bytes {
                return Err(HttpError::BodyTooLarge);
            }

            (length, true)
        }

        BodyKind::UntilEof => (limits.max_body_bytes, false),
    };

    while total < limit {
        let remaining = limit - total;
        let to_read = remaining.min(buffer.len() as u64) as usize;

        let n = match reader.read(&mut buffer[..to_read]) {
            Ok(n) => n,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(HttpError::Io(err)),
        };

        if n == 0 {
            if exact {
                return Err(HttpError::Io(
                    io::ErrorKind::UnexpectedEof.into(),
                ));
            }

            return Ok(total);
        }

        writer
            .write_all(&buffer[..n])
            .map_err(HttpError::Io)?;

        total += n as u64;
    }

    if !exact {
        let mut extra = [0u8; 1];

        match reader.read_exact(&mut extra) {
            Ok(()) => return Err(HttpError::BodyTooLarge),

            Err(err) if err.kind() == io::ErrorKind::UnexpectedEof => {}

            Err(err) => return Err(HttpError::Io(err)),
        }
    }

    Ok(total)
}