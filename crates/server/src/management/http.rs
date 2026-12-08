use std::io::{self, Read};

const MAX_HEADERS: usize = 64;
const MAX_HEAD: usize = 8192 + 4096;
const MAX_CONTENT: usize = 65536;
const READ_CHUNK: usize = 4096;

pub struct Request {
    pub method: String,
    pub uri: String,
    pub headers: Vec<(String, String)>,
}

pub enum Received {
    Request(Request),
    Closed,
}

impl Request {
    fn invalid() -> Request {
        Request {
            method: "GET".to_owned(),
            uri: "/bad-request".to_owned(),
            headers: Vec::new(),
        }
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn has_token(&self, name: &str, token: &str) -> bool {
        self.headers
            .iter()
            .filter(|(key, _)| key.eq_ignore_ascii_case(name))
            .any(|(_, value)| {
                value
                    .split(',')
                    .any(|part| part.trim().eq_ignore_ascii_case(token))
            })
    }

    pub fn has_value(&self, name: &str, wanted: &str) -> bool {
        self.headers.iter().any(|(key, value)| {
            key.eq_ignore_ascii_case(name) && value.eq_ignore_ascii_case(wanted)
        })
    }
}

pub fn read_request(stream: &mut impl Read, pending: &mut Vec<u8>) -> io::Result<Received> {
    loop {
        if let Some(end) = head_end(pending) {
            let request = parse_head(&pending[..end]);
            let length = request.as_ref().map_or(0, content_length);
            let total = end + length.min(MAX_CONTENT);
            while pending.len() < total {
                if !fill(stream, pending)? {
                    return Ok(Received::Closed);
                }
            }
            pending.drain(..total);
            return Ok(Received::Request(request.unwrap_or_else(Request::invalid)));
        }
        if pending.len() > MAX_HEAD {
            pending.clear();
            return Ok(Received::Request(Request::invalid()));
        }
        if !fill(stream, pending)? {
            return Ok(Received::Closed);
        }
    }
}

fn fill(stream: &mut impl Read, pending: &mut Vec<u8>) -> io::Result<bool> {
    let mut chunk = [0u8; READ_CHUNK];
    let read = stream.read(&mut chunk)?;
    pending.extend_from_slice(&chunk[..read]);
    Ok(read > 0)
}

fn head_end(bytes: &[u8]) -> Option<usize> {
    bytes
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|index| index + 4)
}

fn parse_head(head: &[u8]) -> Option<Request> {
    let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut parsed = httparse::Request::new(&mut headers);
    match parsed.parse(head) {
        Ok(httparse::Status::Complete(_)) => {}
        _ => return None,
    }
    Some(Request {
        method: parsed.method?.to_owned(),
        uri: parsed.path?.to_owned(),
        headers: parsed
            .headers
            .iter()
            .map(|header| {
                (
                    header.name.to_owned(),
                    String::from_utf8_lossy(header.value).into_owned(),
                )
            })
            .collect(),
    })
}

fn content_length(request: &Request) -> usize {
    request
        .header("content-length")
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(0)
}

pub fn response(status: &str, headers: &[(&str, String)], body: &[u8]) -> Vec<u8> {
    let mut out = format!("HTTP/1.1 {status}\r\n");
    for (name, value) in headers {
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    out.push_str("\r\n");
    let mut bytes = out.into_bytes();
    bytes.extend_from_slice(body);
    bytes
}
