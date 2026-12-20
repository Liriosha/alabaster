const OPCODE_CONTINUATION: u8 = 0;
const OPCODE_TEXT: u8 = 1;
const OPCODE_BINARY: u8 = 2;
const OPCODE_CLOSE: u8 = 8;
const OPCODE_PING: u8 = 9;
const OPCODE_PONG: u8 = 10;
const MAX_PAYLOAD: u64 = 65536;
const MAX_MESSAGE: usize = 65536;
const PROTOCOL_ERROR: u16 = 1002;
const INVALID_PAYLOAD: u16 = 1007;
const MESSAGE_TOO_BIG: u16 = 1009;
const NORMAL_CLOSURE: u16 = 1000;
const NORMAL_CLOSURE_REASON: &str = "Bye";
const CORRUPTED: &str = "io.netty.handler.codec.http.websocketx.CorruptedWebSocketFrameException";
const TOO_LONG: &str = "io.netty.handler.codec.TooLongFrameException";

pub enum Frame {
    Text(Vec<u8>),
    Binary,
    Ping(Vec<u8>),
    Pong,
    Close(Vec<u8>),
}

pub struct Violation {
    pub close: Option<Vec<u8>>,
    pub exception: String,
}

#[derive(Default)]
pub struct Decoder {
    fragments: usize,
    message: Option<(bool, Vec<u8>)>,
    corrupt: bool,
}

struct Header {
    fin: bool,
    opcode: u8,
    length: usize,
    mask: Option<[u8; 4]>,
    size: usize,
}

impl Decoder {
    pub fn next(&mut self, pending: &mut Vec<u8>) -> Result<Option<Frame>, Violation> {
        if self.corrupt {
            pending.clear();
            return Ok(None);
        }
        loop {
            let header = match self.header(pending) {
                Ok(Some(header)) => header,
                Ok(None) => return Ok(None),
                Err(violation) => {
                    self.corrupt = true;
                    pending.clear();
                    return Err(violation);
                }
            };
            if pending.len() < header.size + header.length {
                return Ok(None);
            }
            let mut payload: Vec<u8> = pending
                .drain(..header.size + header.length)
                .skip(header.size)
                .collect();
            if let Some(mask) = header.mask {
                for (index, byte) in payload.iter_mut().enumerate() {
                    *byte ^= mask[index % 4];
                }
            }
            if let Some(frame) = self.frame(header, payload)? {
                return Ok(Some(frame));
            }
        }
    }

    fn header(&mut self, bytes: &[u8]) -> Result<Option<Header>, Violation> {
        let (Some(&first), Some(&second)) = (bytes.first(), bytes.get(1)) else {
            return Ok(None);
        };
        let fin = first & 0x80 != 0;
        let rsv = (first & 0x70) >> 4;
        let opcode = first & 0x0f;
        let masked = second & 0x80 != 0;
        let short = second & 0x7f;
        if rsv != 0 {
            return Err(violation(
                PROTOCOL_ERROR,
                &format!("RSV != 0 and no extension negotiated, RSV:{rsv}"),
            ));
        }
        if !masked {
            return Err(violation(
                PROTOCOL_ERROR,
                "received a frame that is not masked as expected",
            ));
        }
        self.check_opcode(fin, opcode, short)?;
        let (length, mut size) = match short {
            126 => {
                let Some(raw) = bytes.get(2..4) else {
                    return Ok(None);
                };
                let length = u64::from(u16::from_be_bytes([raw[0], raw[1]]));
                if length < 126 {
                    return Err(violation(
                        PROTOCOL_ERROR,
                        "invalid data frame length (not using minimal length encoding)",
                    ));
                }
                (length, 4)
            }
            127 => {
                let Some(raw) = bytes.get(2..10) else {
                    return Ok(None);
                };
                let length = i64::from_be_bytes(raw.try_into().expect("eight bytes"));
                if length < 0 {
                    return Err(violation(
                        PROTOCOL_ERROR,
                        "invalid data frame length (negative length)",
                    ));
                }
                if length < 65536 {
                    return Err(violation(
                        PROTOCOL_ERROR,
                        "invalid data frame length (not using minimal length encoding)",
                    ));
                }
                (length as u64, 10)
            }
            short => (u64::from(short), 2),
        };
        if length > MAX_PAYLOAD {
            return Err(violation(
                MESSAGE_TOO_BIG,
                &format!("Max frame length of {MAX_PAYLOAD} has been exceeded."),
            ));
        }
        let Some(mask) = bytes.get(size..size + 4) else {
            return Ok(None);
        };
        let mask = Some([mask[0], mask[1], mask[2], mask[3]]);
        size += 4;
        Ok(Some(Header {
            fin,
            opcode,
            length: length as usize,
            mask,
            size,
        }))
    }

    fn check_opcode(&self, fin: bool, opcode: u8, short: u8) -> Result<(), Violation> {
        if opcode > 7 {
            if !fin {
                return Err(violation(PROTOCOL_ERROR, "fragmented control frame"));
            }
            if short > 125 {
                return Err(violation(
                    PROTOCOL_ERROR,
                    "control frame with payload length > 125 octets",
                ));
            }
            if ![OPCODE_CLOSE, OPCODE_PING, OPCODE_PONG].contains(&opcode) {
                return Err(violation(
                    PROTOCOL_ERROR,
                    &format!("control frame using reserved opcode {opcode}"),
                ));
            }
            if opcode == OPCODE_CLOSE && short == 1 {
                return Err(violation(
                    PROTOCOL_ERROR,
                    "received close control frame with payload len 1",
                ));
            }
            return Ok(());
        }
        if ![OPCODE_CONTINUATION, OPCODE_TEXT, OPCODE_BINARY].contains(&opcode) {
            return Err(violation(
                PROTOCOL_ERROR,
                &format!("data frame using reserved opcode {opcode}"),
            ));
        }
        if self.fragments == 0 && opcode == OPCODE_CONTINUATION {
            return Err(violation(
                PROTOCOL_ERROR,
                "received continuation data frame outside fragmented message",
            ));
        }
        if self.fragments != 0 && opcode != OPCODE_CONTINUATION {
            return Err(violation(
                PROTOCOL_ERROR,
                "received non-continuation data frame while inside fragmented message",
            ));
        }
        Ok(())
    }

    fn frame(&mut self, header: Header, payload: Vec<u8>) -> Result<Option<Frame>, Violation> {
        match header.opcode {
            OPCODE_PING => return Ok(Some(Frame::Ping(payload))),
            OPCODE_PONG => return Ok(Some(Frame::Pong)),
            OPCODE_CLOSE => {
                self.corrupt = true;
                return check_close(&payload).map(|()| Some(Frame::Close(payload)));
            }
            _ => {}
        }
        self.fragments = if header.fin { 0 } else { self.fragments + 1 };
        if header.opcode != OPCODE_CONTINUATION {
            self.message = Some((header.opcode == OPCODE_TEXT, Vec::new()));
        }
        let Some((text, mut content)) = self.message.take() else {
            return Ok(None);
        };
        if text
            && (std::str::from_utf8(&payload).is_err()
                && (header.fin || !utf8_prefix(&content, &payload)))
        {
            return Err(self.fail(violation(INVALID_PAYLOAD, "bytes are not UTF-8")));
        }
        if content.len() + payload.len() > MAX_MESSAGE {
            return Err(self.fail(Violation {
                close: None,
                exception: format!("{TOO_LONG}: content length exceeded {MAX_MESSAGE} bytes."),
            }));
        }
        content.extend_from_slice(&payload);
        if !header.fin {
            self.message = Some((text, content));
            return Ok(None);
        }
        if text && std::str::from_utf8(&content).is_err() {
            return Err(self.fail(violation(INVALID_PAYLOAD, "bytes are not UTF-8")));
        }
        Ok(Some(if text {
            Frame::Text(content)
        } else {
            Frame::Binary
        }))
    }

    fn fail(&mut self, violation: Violation) -> Violation {
        self.corrupt = true;
        violation
    }
}

fn utf8_prefix(content: &[u8], payload: &[u8]) -> bool {
    let mut joined = content.to_vec();
    joined.extend_from_slice(payload);
    match std::str::from_utf8(&joined) {
        Ok(_) => true,
        Err(error) => error.error_len().is_none(),
    }
}

fn check_close(payload: &[u8]) -> Result<(), Violation> {
    if payload.is_empty() {
        return Ok(());
    }
    let code = i32::from(i16::from_be_bytes([
        payload[0],
        payload.get(1).copied().unwrap_or(0),
    ]));
    if !valid_close_code(code) {
        return Err(violation(
            PROTOCOL_ERROR,
            &format!("Invalid close frame getStatus code: {code}"),
        ));
    }
    if payload.len() > 2 && std::str::from_utf8(&payload[2..]).is_err() {
        return Err(violation(INVALID_PAYLOAD, "bytes are not UTF-8"));
    }
    Ok(())
}

fn valid_close_code(code: i32) -> bool {
    code < 0 || (1000..=1003).contains(&code) || (1007..=1014).contains(&code) || code >= 3000
}

fn violation(status: u16, reason: &str) -> Violation {
    let mut payload = status.to_be_bytes().to_vec();
    payload.extend_from_slice(reason.as_bytes());
    Violation {
        close: Some(encode(OPCODE_CLOSE, &payload)),
        exception: format!("{CORRUPTED}: {reason}"),
    }
}

pub fn text(payload: &str) -> Vec<u8> {
    encode(OPCODE_TEXT, payload.as_bytes())
}

pub fn pong(payload: &[u8]) -> Vec<u8> {
    encode(OPCODE_PONG, payload)
}

pub fn normal_closure() -> Vec<u8> {
    let mut payload = NORMAL_CLOSURE.to_be_bytes().to_vec();
    payload.extend_from_slice(NORMAL_CLOSURE_REASON.as_bytes());
    encode(OPCODE_CLOSE, &payload)
}

pub fn close(payload: &[u8]) -> Vec<u8> {
    encode(OPCODE_CLOSE, payload)
}

fn encode(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x80 | opcode];
    match payload.len() {
        length if length <= 125 => out.push(length as u8),
        length if length <= 0xffff => {
            out.push(126);
            out.extend_from_slice(&(length as u16).to_be_bytes());
        }
        length => {
            out.push(127);
            out.extend_from_slice(&(length as u64).to_be_bytes());
        }
    }
    out.extend_from_slice(payload);
    out
}
