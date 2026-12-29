use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const READ_LIMIT: Duration = Duration::from_secs(20);
const QUIET: Duration = Duration::from_millis(1500);
const MASK: [u8; 4] = [0x12, 0x34, 0x56, 0x78];
const KEY: &str = "dGhlIHNhbXBsZSBub25jZQ==";

pub struct Client {
    stream: TcpStream,
    pending: Vec<u8>,
}

pub fn connect(port: u16) -> TcpStream {
    let stream =
        TcpStream::connect(("127.0.0.1", port)).expect("the management server accepts connections");
    stream
        .set_read_timeout(Some(READ_LIMIT))
        .expect("the timeout is valid");
    stream
}

pub fn upgrade_request(path: &str, headers: &[(&str, &str)]) -> String {
    let mut request = format!(
        "GET {path} HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {KEY}\r\nSec-WebSocket-Version: 13\r\n"
    );
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    request
}

pub fn http_exchange(stream: &mut TcpStream, request: &str) -> String {
    stream
        .write_all(request.as_bytes())
        .expect("the server reads requests");
    read_http(stream)
}

pub fn read_http(stream: &mut TcpStream) -> String {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 4096];
    stream
        .set_read_timeout(Some(QUIET))
        .expect("the timeout is valid");
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => {
                bytes.extend_from_slice(b"<closed>");
                break;
            }
            Ok(read) => bytes.extend_from_slice(&chunk[..read]),
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                bytes.extend_from_slice(b"<quiet>");
                break;
            }
            Err(error) => {
                bytes.extend_from_slice(format!("<{:?}>", error.kind()).as_bytes());
                break;
            }
        }
    }
    stream
        .set_read_timeout(Some(READ_LIMIT))
        .expect("the timeout is valid");
    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn frame(opcode: u8, fin: bool, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![if fin { 0x80 } else { 0 } | opcode];
    match payload.len() {
        length if length <= 125 => out.push(0x80 | length as u8),
        length if length <= 0xffff => {
            out.push(0x80 | 126);
            out.extend_from_slice(&(length as u16).to_be_bytes());
        }
        length => {
            out.push(0x80 | 127);
            out.extend_from_slice(&(length as u64).to_be_bytes());
        }
    }
    out.extend_from_slice(&MASK);
    out.extend(
        payload
            .iter()
            .enumerate()
            .map(|(index, byte)| byte ^ MASK[index % 4]),
    );
    out
}

impl Client {
    pub fn open(port: u16, secret: &str) -> Client {
        let mut stream = connect(port);
        let answer = http_exchange(
            &mut stream,
            &upgrade_request("/", &[("Authorization", &format!("Bearer {secret}"))]),
        );
        assert!(
            answer.starts_with("HTTP/1.1 101"),
            "the upgrade succeeds: {answer}"
        );
        Client {
            stream,
            pending: Vec::new(),
        }
    }

    pub fn send_raw(&mut self, bytes: &[u8]) {
        self.stream
            .write_all(bytes)
            .expect("the server reads frames");
    }

    pub fn send(&mut self, text: &str) {
        self.send_raw(&frame(1, true, text.as_bytes()));
    }

    pub fn next(&mut self) -> Option<(u8, Vec<u8>)> {
        loop {
            if let Some(parsed) = parse(&self.pending) {
                let (opcode, payload, used) = parsed;
                self.pending.drain(..used);
                return Some((opcode, payload));
            }
            let mut chunk = [0u8; 65536];
            match self.stream.read(&mut chunk) {
                Ok(0) | Err(_) => return None,
                Ok(read) => self.pending.extend_from_slice(&chunk[..read]),
            }
        }
    }

    pub fn until(&mut self, marker: &str) -> Vec<String> {
        self.until_with(marker).0
    }

    pub fn until_with(&mut self, marker: &str) -> (Vec<String>, String) {
        let mut frames = Vec::new();
        loop {
            let Some((opcode, payload)) = self.next() else {
                return (frames, "<closed>".to_owned());
            };
            let text = describe(opcode, &payload);
            if text.contains(marker) {
                return (frames, text);
            }
            frames.push(text);
        }
    }

    pub fn rest(&mut self) -> Vec<String> {
        let mut frames = Vec::new();
        while let Some((opcode, payload)) = self.next() {
            frames.push(describe(opcode, &payload));
        }
        frames.push("<closed>".to_owned());
        frames
    }
}

pub fn describe(opcode: u8, payload: &[u8]) -> String {
    match opcode {
        1 => String::from_utf8_lossy(payload).into_owned(),
        8 if payload.len() >= 2 => format!(
            "close {} {}",
            u16::from_be_bytes([payload[0], payload[1]]),
            String::from_utf8_lossy(&payload[2..])
        ),
        other => format!("opcode {other} {payload:?}"),
    }
}

fn parse(bytes: &[u8]) -> Option<(u8, Vec<u8>, usize)> {
    let (&first, &second) = (bytes.first()?, bytes.get(1)?);
    let (length, start) = match second & 0x7f {
        126 => (
            usize::from(u16::from_be_bytes([*bytes.get(2)?, *bytes.get(3)?])),
            4,
        ),
        127 => (
            u64::from_be_bytes(bytes.get(2..10)?.try_into().ok()?) as usize,
            10,
        ),
        short => (usize::from(short), 2),
    };
    let payload = bytes.get(start..start + length)?.to_vec();
    Some((first & 0x0f, payload, start + length))
}
