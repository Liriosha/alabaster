use std::net::UdpSocket;
use std::time::Duration;

const REPLY_LIMIT: Duration = Duration::from_secs(5);
const NO_REPLY_WAIT: Duration = Duration::from_millis(1500);
const MAGIC: [u8; 2] = [0xFE, 0xFD];
const HANDSHAKE: u8 = 9;
const STATUS: u8 = 0;
const SESSION: [u8; 4] = [0, 0, 0, 1];
const ODD_SESSION: [u8; 4] = [0xFF, 0xFE, 0x80, 0x41];
const MAX_REPLY: usize = 2048;

pub const READY: &str = "Query running on";
pub const PROPERTIES: &str = "enable-query=true\nmotd=Parity \\u00e9 query\nmax-players=9\n";

pub fn transcript(port: u16) -> Vec<String> {
    let socket = UdpSocket::bind(("127.0.0.1", 0)).expect("a local UDP port is free");
    socket
        .connect(("127.0.0.1", port))
        .expect("the query port is reachable");
    let mut lines = Vec::new();
    let challenge = handshake(&socket, SESSION, &mut lines);
    lines.push(request(
        &socket,
        &stat(SESSION, challenge, false),
        REPLY_LIMIT,
    ));
    lines.push(request(
        &socket,
        &stat(SESSION, challenge, true),
        REPLY_LIMIT,
    ));
    lines.push(request(
        &socket,
        &stat(SESSION, challenge.wrapping_add(1), false),
        NO_REPLY_WAIT,
    ));
    lines.push(request(
        &socket,
        &[0xFE, 0xFD, 0x05, 0, 0, 0, 1],
        NO_REPLY_WAIT,
    ));
    lines.push(request(&socket, &[0xFE, 0xFC, 0x09], NO_REPLY_WAIT));
    let odd = handshake(&socket, ODD_SESSION, &mut lines);
    lines.push(request(&socket, &stat(ODD_SESSION, odd, true), REPLY_LIMIT));
    lines
}

fn handshake(socket: &UdpSocket, session: [u8; 4], lines: &mut Vec<String>) -> i32 {
    let mut packet = MAGIC.to_vec();
    packet.push(HANDSHAKE);
    packet.extend_from_slice(&session);
    socket.send(&packet).expect("the query port takes packets");
    socket
        .set_read_timeout(Some(REPLY_LIMIT))
        .expect("the timeout is valid");
    let mut reply = [0u8; MAX_REPLY];
    let length = socket.recv(&mut reply).expect("the handshake is answered");
    let reply = &reply[..length];
    let digits_start = reply
        .iter()
        .rposition(|byte| !byte.is_ascii_digit() && *byte != 0)
        .map_or(0, |index| index + 1);
    let digits = String::from_utf8_lossy(&reply[digits_start..length - 1]).into_owned();
    lines.push(format!(
        "challenge {:?} <digits> {:?}",
        &reply[..digits_start],
        &reply[length - 1..]
    ));
    digits.parse().expect("the challenge is a number")
}

fn stat(session: [u8; 4], challenge: i32, full: bool) -> Vec<u8> {
    let mut packet = MAGIC.to_vec();
    packet.push(STATUS);
    packet.extend_from_slice(&session);
    packet.extend_from_slice(&challenge.to_be_bytes());
    if full {
        packet.extend_from_slice(&[0; 4]);
    }
    packet
}

fn request(socket: &UdpSocket, packet: &[u8], wait: Duration) -> String {
    socket.send(packet).expect("the query port takes packets");
    socket
        .set_read_timeout(Some(wait))
        .expect("the timeout is valid");
    let mut reply = [0u8; MAX_REPLY];
    match socket.recv(&mut reply) {
        Ok(length) => format!("reply {:?}", String::from_utf8_lossy(&reply[..length])),
        Err(_) => "no reply".to_owned(),
    }
}
