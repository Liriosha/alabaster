use crate::clock::Moment;
use std::collections::HashMap;
use std::io::ErrorKind;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use calcite_data::VERSION_NAME;

use super::generic::{GenericThread, current_thread};
use crate::log;
use crate::properties::ServerProperties;
use crate::status::StatusBoard;

const LISTENER: &str = "Query Listener";
const ANY_ADDRESS: &str = "0.0.0.0";
const MAX_PACKET: usize = 1460;
const RECEIVE_TIMEOUT: Duration = Duration::from_millis(500);
const CHALLENGE_CHECK: Duration = Duration::from_secs(30);
const RULES_CACHE: Duration = Duration::from_secs(5);
const MAGIC: [u8; 2] = [0xFE, 0xFD];
const STATUS: u8 = 0;
const HANDSHAKE: u8 = 9;
const FULL_STAT_LENGTH: usize = 15;
const CHALLENGE_BOUND: u32 = 1 << 24;
const GAME_TYPE: &str = "SMP";
const GAME_ID: &str = "MINECRAFT";

pub struct QuerySettings {
    pub server_ip: String,
    pub host_ip: String,
    pub port: u16,
    pub server_port: i32,
    pub server_name: String,
    pub max_players: i32,
    pub world_name: String,
}

struct Challenge {
    created: Moment,
    value: i32,
    ident: [u8; 4],
}

struct Listener {
    settings: QuerySettings,
    status: Arc<StatusBoard>,
    challenges: HashMap<SocketAddr, Challenge>,
    last_check: Moment,
    rules: Option<(Moment, Vec<u8>)>,
}

pub struct Query(GenericThread);

pub fn create(
    properties: &ServerProperties,
    port: i32,
    world_name: &str,
    status: Arc<StatusBoard>,
    caller: &str,
) -> Option<Query> {
    let query_port = properties.query_port;
    if !(1..=65535).contains(&query_port) {
        log::warn_from(
            caller,
            &format!(
                "Invalid query port {query_port} found in server.properties (queries disabled)"
            ),
        );
        return None;
    }
    let settings = settings(properties, query_port as u16, port, world_name, caller);
    let socket = match bind(&settings) {
        Ok(socket) => socket,
        Err(error) => {
            log::warn_from(
                caller,
                &format!(
                    "Unable to initialise query system on {}:{}\n{error}",
                    settings.server_ip, settings.port
                ),
            );
            return None;
        }
    };
    let listener = Listener {
        settings,
        status,
        challenges: HashMap::new(),
        last_check: Moment::now(),
        rules: None,
    };
    GenericThread::start(LISTENER.to_owned(), caller, move |running| {
        listener.run(&socket, &running)
    })
    .ok()
    .map(Query)
}

fn settings(
    properties: &ServerProperties,
    port: u16,
    server_port: i32,
    world_name: &str,
    caller: &str,
) -> QuerySettings {
    let configured = &properties.server_ip;
    let (server_ip, host_ip) = if !configured.is_empty() && configured != ANY_ADDRESS {
        (configured.clone(), configured.clone())
    } else {
        (ANY_ADDRESS.to_owned(), local_host_address(caller))
    };
    QuerySettings {
        server_ip,
        host_ip,
        port,
        server_port,
        server_name: properties.motd.clone(),
        max_players: properties.max_players,
        world_name: world_name.to_owned(),
    }
}

fn local_host_address(caller: &str) -> String {
    let host = crate::system_info::host_name();
    match (host.as_str(), 0)
        .to_socket_addrs()
        .ok()
        .and_then(|mut addresses| addresses.find(SocketAddr::is_ipv4))
    {
        Some(address) => address.ip().to_string(),
        None => {
            log::warn_from(
                caller,
                "Unable to determine local host IP, please set server-ip in server.properties",
            );
            ANY_ADDRESS.to_owned()
        }
    }
}

fn bind(settings: &QuerySettings) -> std::io::Result<UdpSocket> {
    let socket = UdpSocket::bind((settings.server_ip.as_str(), settings.port))?;
    socket.set_read_timeout(Some(RECEIVE_TIMEOUT))?;
    Ok(socket)
}

impl Listener {
    fn run(mut self, socket: &UdpSocket, running: &AtomicBool) {
        log::info_from(
            &current_thread(),
            &format!(
                "Query running on {}:{}",
                self.settings.server_ip, self.settings.port
            ),
        );
        self.last_check = Moment::now();
        let mut buffer = [0u8; MAX_PACKET];
        while running.load(Ordering::Relaxed) {
            match socket.recv_from(&mut buffer) {
                Ok((length, from)) => {
                    self.prune();
                    if let Some(reply) = self.process(&buffer[..length], from) {
                        let _ = socket.send_to(&reply, from);
                    }
                }
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    self.prune()
                }
                Err(error) if error.kind() == ErrorKind::ConnectionRefused => {}
                Err(error) => {
                    log::warn_from(&current_thread(), &format!("Unexpected exception\n{error}"))
                }
            }
        }
    }

    fn prune(&mut self) {
        let now = Moment::now();
        if now.duration_since(self.last_check) >= CHALLENGE_CHECK {
            self.last_check = now;
            self.challenges
                .retain(|_, challenge| challenge.created >= now);
        }
    }

    fn process(&mut self, packet: &[u8], from: SocketAddr) -> Option<Vec<u8>> {
        if packet.len() < 3 || packet[..2] != MAGIC {
            return None;
        }
        match packet[2] {
            HANDSHAKE => Some(self.challenge(packet, from)),
            STATUS => {
                let challenge = self.challenges.get(&from)?;
                if challenge.value != big_endian_at(packet, 7) {
                    return None;
                }
                let ident = challenge.ident;
                Some(if packet.len() == FULL_STAT_LENGTH {
                    self.rules(ident)
                } else {
                    self.basic(ident)
                })
            }
            _ => None,
        }
    }

    fn challenge(&mut self, packet: &[u8], from: SocketAddr) -> Vec<u8> {
        let ident = [3, 4, 5, 6].map(|index| packet.get(index).copied().unwrap_or(0));
        let value = random_challenge();
        let mut reply = format!("\t{}{value}", String::from_utf8_lossy(&ident)).into_bytes();
        reply.push(0);
        self.challenges.insert(
            from,
            Challenge {
                created: Moment::now(),
                value,
                ident,
            },
        );
        reply
    }

    fn basic(&self, ident: [u8; 4]) -> Vec<u8> {
        let current = self.status.current();
        let mut out = vec![STATUS];
        out.extend_from_slice(&ident);
        for text in [
            &self.settings.server_name,
            GAME_TYPE,
            &self.settings.world_name,
        ] {
            push_string(&mut out, text);
        }
        push_string(&mut out, &current.players.len().to_string());
        push_string(&mut out, &self.settings.max_players.to_string());
        out.extend_from_slice(&(self.settings.server_port as i16).to_le_bytes());
        push_string(&mut out, &self.settings.host_ip);
        out
    }

    fn rules(&mut self, ident: [u8; 4]) -> Vec<u8> {
        let now = Moment::now();
        if let Some((built, cached)) = &self.rules
            && now < *built + RULES_CACHE
        {
            let mut reply = cached.clone();
            reply[1..5].copy_from_slice(&ident);
            return reply;
        }
        let reply = self.build_rules(ident);
        self.rules = Some((now, reply.clone()));
        reply
    }

    fn build_rules(&self, ident: [u8; 4]) -> Vec<u8> {
        let current = self.status.current();
        let mut out = vec![STATUS];
        out.extend_from_slice(&ident);
        push_string(&mut out, "splitnum");
        out.extend_from_slice(&[128, 0]);
        let values = [
            ("hostname", self.settings.server_name.clone()),
            ("gametype", GAME_TYPE.to_owned()),
            ("game_id", GAME_ID.to_owned()),
            ("version", VERSION_NAME.to_owned()),
            ("plugins", String::new()),
            ("map", self.settings.world_name.clone()),
            ("numplayers", current.players.len().to_string()),
            ("maxplayers", self.settings.max_players.to_string()),
            ("hostport", self.settings.server_port.to_string()),
            ("hostip", self.settings.host_ip.clone()),
        ];
        for (key, value) in values {
            push_string(&mut out, key);
            push_string(&mut out, &value);
        }
        out.extend_from_slice(&[0, 1]);
        push_string(&mut out, "player_");
        out.push(0);
        for player in &current.players {
            push_string(&mut out, player);
        }
        out.push(0);
        out
    }
}

impl Query {
    pub fn stop(mut self, caller: &str) {
        self.0.stop(caller);
    }
}

fn push_string(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(text.as_bytes());
    out.push(0);
}

fn big_endian_at(packet: &[u8], offset: usize) -> i32 {
    if packet.len() < offset + 4 {
        return 0;
    }
    i32::from_be_bytes([
        packet[offset],
        packet[offset + 1],
        packet[offset + 2],
        packet[offset + 3],
    ])
}

fn random_challenge() -> i32 {
    let mut bytes = [0u8; 4];
    getrandom::fill(&mut bytes).expect("the operating system provides random numbers");
    (u32::from_le_bytes(bytes) % CHALLENGE_BOUND) as i32
}
