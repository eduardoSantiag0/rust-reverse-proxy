use std::io::{Read, Write};

use super::{BodyKind, HttpError, Limits};

/// Passo 7: copie apenas o corpo, respeitando o limite inclusive em UntilEof.
pub fn copy_body<R: Read, W: Write>(
    _reader: &mut R,
    _writer: &mut W,
    _body: BodyKind,
    _limits: &Limits,
) -> Result<u64, HttpError> {
    todo!("Passo 7: streaming")
}
