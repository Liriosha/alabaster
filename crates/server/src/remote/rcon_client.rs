use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use super::generic::current_thread;
use crate::log;
use crate::messages::{Event, EventSender, RconRequest};

const MAX_PACKET: usize = 1460;
const MIN_PACKET: usize = 10;
const EXEC_COMMAND: i32 = 2;
const AUTH: i32 = 3;
const RESPONSE_VALUE: i32 = 0;
const AUTH_RESPONSE: i32 = 2;
const AUTH_FAILURE: i32 = -1;
const CHUNK_UNITS: usize = 4096;
const HEADER: usize = 12;
const LONE_SURROGATE: char = '?';

pub fn serve(
    mut stream: TcpStream,
    name: &str,
    password: &str,
    events: &EventSender,
    running: &AtomicBool,
) {
    let mut authed = false;
    let mut buffer = [0u8; MAX_PACKET];
    while running.load(Ordering::Relaxed) {
        let Ok(read) = stream.read(&mut buffer) else {
            break;
        };
        if read < MIN_PACKET || int_at(&buffer, 0, read) != read as i32 - 4 {
            break;
        }
        let request = int_at(&buffer, 4, read);
        let kind = int_at(&buffer, 8, MAX_PACKET);
        let payload = string_at(&buffer, HEADER, read);
        let written = match kind {
            EXEC_COMMAND if authed => respond(&mut stream, request, &run(events, payload)),
            EXEC_COMMAND => send(&mut stream, AUTH_FAILURE, AUTH_RESPONSE, ""),
            AUTH if !payload.is_empty() && payload == password => {
                authed = true;
                send(&mut stream, request, AUTH_RESPONSE, "")
            }
            AUTH => {
                authed = false;
                send(&mut stream, AUTH_FAILURE, AUTH_RESPONSE, "")
            }
            other => respond(
                &mut stream,
                request,
                &format!("Unknown request {:x}", other as u32),
            ),
        };
        if written.is_err() {
            break;
        }
    }
    let _ = stream.shutdown(Shutdown::Both);
    log::info_from(&current_thread(), &format!("Thread {name} shutting down"));
    running.store(false, Ordering::Relaxed);
}

fn run(events: &EventSender, command: String) -> String {
    let (reply, answer) = mpsc::channel();
    let failed = || format!("Error executing: {command} (null)");
    if events
        .send(Event::Rcon(RconRequest {
            command: command.clone(),
            reply,
        }))
        .is_err()
    {
        return failed();
    }
    answer.recv().unwrap_or_else(|_| failed())
}

fn int_at(buffer: &[u8], offset: usize, length: usize) -> i32 {
    if length < offset + 4 {
        return 0;
    }
    i32::from_le_bytes([
        buffer[offset],
        buffer[offset + 1],
        buffer[offset + 2],
        buffer[offset + 3],
    ])
}

fn string_at(buffer: &[u8], offset: usize, length: usize) -> String {
    let max = length - 1;
    let mut end = offset.min(max);
    while buffer[end] != 0 && end < max {
        end += 1;
    }
    String::from_utf8_lossy(&buffer[offset..end.max(offset)]).into_owned()
}

fn respond(stream: &mut TcpStream, request: i32, response: &str) -> std::io::Result<()> {
    let units: Vec<u16> = response.encode_utf16().collect();
    if units.is_empty() {
        return send(stream, request, RESPONSE_VALUE, "");
    }
    for chunk in units.chunks(CHUNK_UNITS) {
        send(stream, request, RESPONSE_VALUE, &java_string(chunk))?;
    }
    Ok(())
}

fn java_string(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied())
        .map(|unit| unit.unwrap_or(LONE_SURROGATE))
        .collect()
}

fn send(stream: &mut TcpStream, request: i32, kind: i32, text: &str) -> std::io::Result<()> {
    let bytes = text.as_bytes();
    let mut packet = Vec::with_capacity(bytes.len() + 14);
    packet.extend_from_slice(&(bytes.len() as i32 + 10).to_le_bytes());
    packet.extend_from_slice(&request.to_le_bytes());
    packet.extend_from_slice(&kind.to_le_bytes());
    packet.extend_from_slice(bytes);
    packet.extend_from_slice(&[0, 0]);
    stream.write_all(&packet)
}
