use std::io::{self, BufRead, Read, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind { None, Length(u64), UntilEof }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header { pub name: String, pub value: Vec<u8> }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestHead {
    pub method: String,
    pub target: String,
    pub version: String,
    pub headers: Vec<Header>,
    pub body: BodyKind,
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
pub enum HttpError { Io(io::Error), Malformed, HeaderTooLarge, BodyTooLarge, Unsupported, Incomplete }
impl From<io::Error> for HttpError {
    fn from(err: io::Error) -> Self { Self::Io(err) }
}

/// Passo 2: leia apenas os cabeçalhos; mantenha o corpo no leitor original.
pub fn read_request_head<R: BufRead>(_reader: &mut R, _limits: &Limits) -> Result<RequestHead, HttpError> {
    todo!("Passo 2: parsing de requisições")
}

/// Passo 3: o método original é necessário para decidir o framing da resposta.
pub fn read_response_head<R: BufRead>(_reader: &mut R, _method: &str, _limits: &Limits) -> Result<ResponseHead, HttpError> {
    todo!("Passo 3: parsing de respostas")
}

/// Passo 7: copie apenas o corpo, respeitando o limite inclusive em UntilEof.
pub fn copy_body<R: Read, W: Write>(_reader: &mut R, _writer: &mut W, _body: BodyKind, _limits: &Limits) -> Result<u64, HttpError> {
    todo!("Passo 7: streaming")
}
