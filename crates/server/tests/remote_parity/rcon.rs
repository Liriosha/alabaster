use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const READ_LIMIT: Duration = Duration::from_secs(20);
const CHUNK_UNITS: usize = 4096;
const PASSWORD: &str = "parity-secret";
const EXEC: i32 = 2;
const AUTH: i32 = 3;
const RULE_CHOICES: &str = "/gamerule (";
const USAGE_PREFIX: &str = "/gamerule ";

pub const READY: &str = "RCON running on";
pub const PROPERTIES: &str =
    "enable-rcon=true\nrcon.password=parity-secret\nbroadcast-rcon-to-ops=true\n";

enum Step {
    Packet(i32, i32, &'static str),
    Raw(&'static [u8]),
}

const SESSION: [Step; 13] = [
    Step::Packet(1, EXEC, "list"),
    Step::Packet(2, AUTH, "wrong"),
    Step::Packet(3, AUTH, ""),
    Step::Packet(4, AUTH, PASSWORD),
    Step::Packet(5, EXEC, "list"),
    Step::Packet(6, EXEC, "/seed"),
    Step::Packet(7, EXEC, "say hello from \u{e9} rcon"),
    Step::Packet(8, EXEC, "time query daytime"),
    Step::Packet(9, EXEC, "nosuchcommand arg"),
    Step::Packet(10, EXEC, "help"),
    Step::Packet(-5, 77, "anything"),
    Step::Packet(11, EXEC, ""),
    Step::Raw(b"\x05\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00ab\x00\x00"),
];

pub const EXPERIMENTS: &str = "enable-rcon=true\nrcon.password=parity-secret\ninitial-enabled-packs=vanilla,minecart_improvements\n";

const EXPERIMENT_SESSION: [Step; 6] = [
    Step::Packet(1, AUTH, PASSWORD),
    Step::Packet(2, EXEC, "gamerule max_minecart_speed"),
    Step::Packet(3, EXEC, "gamerule minecraft:max_minecart_speed 20"),
    Step::Packet(4, EXEC, "gamerule max_minecart_speed"),
    Step::Packet(5, EXEC, "gamerule max_minecart_speed 0"),
    Step::Packet(6, EXEC, "help gamerule"),
];

pub fn experiment_transcript(port: u16) -> Vec<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("RCON accepts connections");
    stream
        .set_read_timeout(Some(READ_LIMIT))
        .expect("the timeout is valid");
    run_steps(&mut stream, &EXPERIMENT_SESSION)
        .into_iter()
        .map(|line| sorted_usages(&line))
        .collect()
}

fn sorted_usages(line: &str) -> String {
    let Some(start) = line.find(USAGE_PREFIX) else {
        return line.to_owned();
    };
    let end = line
        .rfind('"')
        .filter(|end| *end > start)
        .unwrap_or(line.len());
    let mut usages: Vec<&str> = line[start..end]
        .split(USAGE_PREFIX)
        .filter(|usage| !usage.is_empty())
        .collect();
    usages.sort_unstable();
    format!(
        "{}{USAGE_PREFIX}{}{}",
        &line[..start],
        usages.join(USAGE_PREFIX),
        &line[end..]
    )
}

fn run_steps(stream: &mut TcpStream, steps: &[Step]) -> Vec<String> {
    let mut lines = Vec::new();
    for step in steps {
        let sent = match step {
            Step::Packet(id, kind, text) => packet(*id, *kind, text),
            Step::Raw(bytes) => bytes.to_vec(),
        };
        stream.write_all(&sent).expect("RCON reads requests");
        lines.extend(replies(stream));
    }
    lines
}

pub fn transcript(port: u16) -> Vec<String> {
    let mut lines = Vec::new();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("RCON accepts connections");
    stream
        .set_read_timeout(Some(READ_LIMIT))
        .expect("the timeout is valid");
    for step in &SESSION {
        let sent = match step {
            Step::Packet(id, kind, text) => packet(*id, *kind, text),
            Step::Raw(bytes) => bytes.to_vec(),
        };
        stream.write_all(&sent).expect("RCON reads requests");
        lines.extend(replies(&mut stream));
    }
    let mut short = TcpStream::connect(("127.0.0.1", port)).expect("RCON accepts connections");
    short
        .set_read_timeout(Some(READ_LIMIT))
        .expect("the timeout is valid");
    short
        .write_all(b"\x01\x02\x03")
        .expect("RCON reads requests");
    lines.push(format!("short packet: {}", ending(&mut short)));
    lines
}

fn packet(id: i32, kind: i32, text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(text.len() as i32 + 10).to_le_bytes());
    out.extend_from_slice(&id.to_le_bytes());
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(text.as_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

fn replies(stream: &mut TcpStream) -> Vec<String> {
    let mut packets = Vec::new();
    let mut text = String::new();
    loop {
        let mut length = [0u8; 4];
        if let Err(error) = stream.read_exact(&mut length) {
            return vec![format!(
                "closed: {:?}",
                error.kind() == ErrorKind::UnexpectedEof
            )];
        }
        let length = i32::from_le_bytes(length) as usize;
        let mut body = vec![0u8; length];
        stream.read_exact(&mut body).expect("a reply arrives whole");
        let id = i32::from_le_bytes(body[0..4].try_into().expect("four bytes"));
        let kind = i32::from_le_bytes(body[4..8].try_into().expect("four bytes"));
        let chunk = String::from_utf8_lossy(&body[8..length - 2]).into_owned();
        let units = chunk.encode_utf16().count();
        packets.push(format!("{id} {kind} {units} {:?}", &body[length - 2..]));
        text.push_str(&chunk);
        if units < CHUNK_UNITS {
            return vec![format!(
                "reply {} {:?}",
                packets.join(", "),
                sorted_rule_choices(&text)
            )];
        }
    }
}

fn sorted_rule_choices(text: &str) -> String {
    let Some(start) = text
        .find(RULE_CHOICES)
        .map(|index| index + RULE_CHOICES.len())
    else {
        return text.to_owned();
    };
    let Some(end) = text[start..].find(')').map(|offset| start + offset) else {
        return text.to_owned();
    };
    let mut choices: Vec<&str> = text[start..end].split('|').collect();
    choices.sort_unstable();
    format!("{}{}{}", &text[..start], choices.join("|"), &text[end..])
}

fn ending(stream: &mut TcpStream) -> String {
    let mut rest = Vec::new();
    match stream.read_to_end(&mut rest) {
        Ok(_) => format!("closed after {rest:?}"),
        Err(error) => format!("error {:?}", error.kind()),
    }
}
