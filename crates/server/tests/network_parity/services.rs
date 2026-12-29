use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread;

use calcite_java::base64;
use calcite_java::uuid::name_uuid_from_bytes;
use getrandom::SysRng;
use rsa::PrivateKey;
use rsa::pkcs8::EncodePublicKey;
use sha1::{Digest, Sha1};

const MOJANG_KEY_BITS: usize = 2048;
const DISCOVERY: &str = "/discovery";
const PUBLIC_KEYS: &str = "/publickeys";
const HAS_JOINED: &str = "/session/minecraft/hasJoined";
const BY_NAME: &str = "/profiles/byname/";
const BY_ID: &str = "/session/minecraft/profile/";
const BULK_BY_NAME: &str = "/profiles/bulk";
const UNKNOWN_PREFIX: &str = "ghost";
pub const PREMIUM: &str = "Premium";
pub const TWICE: &str = "Twice";
pub const GHOST: &str = "Ghost";
pub const OUTAGE: &str = "Outage";
pub const GARBLED: &str = "Garbled";
pub const NAMELESS: &str = "Nameless";
const HANGUP: &str = "hangup";
const DETAILED: &str = "detailed";
const DETAILED_ANSWER: &str = r#"{"path":"/profiles","error":"Refused","details":{"zone":"west","count":3,"again":{"second":true,"first":[1,"two",null]}},"errorMessage":"Not today"}"#;
const DOUBLED: &str = "doubled";
const DOUBLED_ANSWER: &str =
    r#"{"path":"/profiles","details":{"zone":"west","count":3,"zone":"east"}}"#;
pub const MISFILED: &str = "Misfiled";
pub const CROWDED: &str = "Crowded";
const MISFILED_ID: &str = "0123456789abcdef0123456789abcdeg";
const CROWDED_ID: &str = "0123456789abcdef0123456789abcdef0";
const MASKED: &str = "masked";
const FILTER_CHAT: &str = "/v1/chat";
const FILTER_JOIN: &str = "/v1/join";
const FILTER_LEAVE: &str = "/v1/leave";
const FILTER_HEADERS: [&str; 4] = ["authorization", "content-type", "accept", "user-agent"];
const SWEAR: &str = "darn";
const BANNED_TEXT: &str = "blocked";
const FILTER_OUTAGE: &str = "outage";
const FILTER_SILENT: &str = "nothing";
const FILTER_GARBLED: &str = "garbled";

pub static MOJANG_KEY: LazyLock<MojangKey> = LazyLock::new(MojangKey::generate);

pub struct MojangKey {
    private: PrivateKey,
    public_der: Vec<u8>,
}

impl MojangKey {
    fn generate() -> MojangKey {
        let private = PrivateKey::new(&mut SysRng, MOJANG_KEY_BITS).expect("key generation works");
        let public_der = private
            .to_public_key()
            .to_public_key_der()
            .expect("public keys encode")
            .into_vec();
        MojangKey {
            private,
            public_der,
        }
    }

    pub fn sign(&self, payload: &[u8]) -> Vec<u8> {
        self.private
            .pkcs1v15_sign_prehash::<Sha1>(&Sha1::digest(payload))
            .expect("payloads are hashed first")
    }
}

#[derive(Default)]
struct Ledger {
    joined: HashSet<(String, String)>,
    requests: Vec<String>,
}

pub struct MockServices {
    pub base: String,
    pub discovery_url: String,
    ledger: Arc<Mutex<Ledger>>,
    address: SocketAddr,
    stopped: Arc<AtomicBool>,
}

impl MockServices {
    pub fn start(key: &MojangKey) -> MockServices {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port is free");
        let address = listener.local_addr().expect("bound");
        let base = format!("http://{address}");
        let ledger = Arc::new(Mutex::new(Ledger::default()));
        let routes = Arc::new(Routes {
            discovery: discovery(&base),
            public_keys: public_keys(&base64::encode(&key.public_der)),
        });
        let shared = Arc::clone(&ledger);
        let stopped = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stopped);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if stopping.load(Ordering::SeqCst) {
                    return;
                }
                let ledger = Arc::clone(&shared);
                let routes = Arc::clone(&routes);
                thread::spawn(move || answer(stream, &routes, &ledger));
            }
        });
        MockServices {
            discovery_url: format!("{base}{DISCOVERY}"),
            base,
            ledger,
            address,
            stopped,
        }
    }

    pub fn expect_join(&self, name: &str, server_id: &str) {
        self.ledger
            .lock()
            .expect("ledger")
            .joined
            .insert((name.to_owned(), server_id.to_owned()));
    }

    pub fn requests(&self) -> Vec<String> {
        self.ledger.lock().expect("ledger").requests.clone()
    }
}

impl Drop for MockServices {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.address);
    }
}

struct Routes {
    discovery: String,
    public_keys: String,
}

fn discovery(base: &str) -> String {
    format!(
        concat!(
            "{{\"environment\":\"parity\",\"product\":\"minecraft\",\"discovery\":{{",
            "\"authentication\":{{\"endpoints\":{{\"getPublicKeys\":{{\"uri\":\"{base}{keys}\"}}}}}},",
            "\"session\":{{\"endpoints\":{{\"verify\":{{\"uri\":\"{base}{joined}\"}},\"getProfileById\":{{\"uri\":\"{base}{by_id}{{profileId}}\"}}}}}},",
            "\"profiles\":{{\"endpoints\":{{\"getTexture\":{{\"validUris\":[\"{base}/texture/{{textureId}}\"]}},",
            "\"getByName\":{{\"uri\":\"{base}{by_name}{{name}}\"}},\"getManyByName\":{{\"uri\":\"{base}{bulk}\"}}}}}}",
            "}}}}"
        ),
        base = base,
        keys = PUBLIC_KEYS,
        joined = HAS_JOINED,
        by_name = BY_NAME,
        bulk = BULK_BY_NAME,
        by_id = BY_ID
    )
}

fn public_keys(key: &str) -> String {
    format!(
        "{{\"profilePropertyKeys\":[{{\"publicKey\":\"{key}\"}}],\"playerCertificateKeys\":[{{\"publicKey\":\"{key}\"}}]}}"
    )
}

pub fn profile_id(name: &str) -> u128 {
    name_uuid_from_bytes(format!("Mojang:{name}").as_bytes())
}

fn joined_profile(name: &str) -> String {
    let id = profile_id(name);
    let textures = base64::encode(format!("{{\"profileName\":\"{name}\"}}").as_bytes());
    format!(
        concat!(
            "{{\"id\":\"{id:032x}\",\"name\":\"{name}\",\"properties\":[",
            "{{\"name\":\"textures\",\"value\":\"{textures}\",\"signature\":\"c2lnbmVk\"}},",
            "{{\"name\":\"note\",\"value\":\"unsigned\"}},",
            "{{\"name\":\"textures\",\"value\":\"c2Vjb25k\",\"signature\":\"YWdhaW4=\"}}",
            "],\"profileActions\":[]}}"
        ),
        id = id,
        name = name,
        textures = textures
    )
}

enum Reply {
    Json(String),
    Empty(u16, &'static str),
    Hangup,
    Error(u16, &'static str, String),
}

fn answer(mut stream: TcpStream, routes: &Routes, ledger: &Mutex<Ledger>) {
    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    let mut header = String::new();
    let mut headers = Vec::new();
    while reader.read_line(&mut header).is_ok_and(|read| read > 0) && header.trim() != "" {
        if let Some((name, value)) = header.split_once(':') {
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
        header.clear();
    }
    let length = headers
        .iter()
        .find(|(name, _)| name == "content-length")
        .and_then(|(_, value)| value.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    let body = String::from_utf8_lossy(&body).into_owned();
    let target = request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let arguments: Vec<(&str, &str)> = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .collect();
    let argument = |key: &str| {
        arguments
            .iter()
            .find(|(name, _)| *name == key)
            .map_or("", |(_, value)| value)
    };
    let reply = {
        let mut ledger = ledger.lock().expect("ledger");
        if [FILTER_CHAT, FILTER_JOIN, FILTER_LEAVE].contains(&path) {
            ledger.requests.push(filter_request(path, &headers, &body));
        } else if path == BULK_BY_NAME {
            ledger.requests.push(format!("POST {path} {body}"));
        } else {
            ledger.requests.push(masked_request(path, &arguments));
        }
        match path {
            FILTER_CHAT => filter_verdict(&body),
            FILTER_JOIN | FILTER_LEAVE => Reply::Json("{}".to_owned()),
            DISCOVERY => Reply::Json(routes.discovery.clone()),
            BULK_BY_NAME => profiles_by_names(&body),
            PUBLIC_KEYS => Reply::Json(routes.public_keys.clone()),
            HAS_JOINED => {
                let name = argument("username");
                let joined = ledger
                    .joined
                    .contains(&(name.to_owned(), argument("serverId").to_owned()));
                match name {
                    GHOST => Reply::Empty(204, "No Content"),
                    OUTAGE => Reply::Empty(500, "Internal Server Error"),
                    GARBLED => Reply::Json("{not json".to_owned()),
                    NAMELESS if joined => Reply::Json(format!("{{\"name\":\"{name}\"}}")),
                    MISFILED if joined => {
                        Reply::Json(format!("{{\"id\":\"{MISFILED_ID}\",\"name\":\"{name}\"}}"))
                    }
                    CROWDED if joined => {
                        Reply::Json(format!("{{\"id\":\"{CROWDED_ID}\",\"name\":\"{name}\"}}"))
                    }
                    _ if joined => Reply::Json(joined_profile(name)),
                    _ => Reply::Empty(204, "No Content"),
                }
            }
            _ => match (path.strip_prefix(BY_NAME), path.strip_prefix(BY_ID)) {
                (Some(name), _) => profile_by_name(path, name),
                (_, Some(id)) => profile_by_id(id),
                _ => Reply::Empty(404, "Not Found"),
            },
        }
    };
    let response = match reply {
        Reply::Hangup => return,
        Reply::Json(body) => format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ),
        Reply::Empty(status, reason) => {
            format!("HTTP/1.1 {status} {reason}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        }
        Reply::Error(status, reason, body) => format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ),
    };
    let _ = stream.write_all(response.as_bytes());
}

fn profile_by_name(path: &str, name: &str) -> Reply {
    match name {
        _ if name == PREMIUM.to_lowercase() => Reply::Json(format!(
            "{{\"id\":\"{:032x}\",\"name\":\"{PREMIUM}\"}}",
            profile_id(PREMIUM)
        )),
        _ if name == OUTAGE.to_lowercase() => Reply::Empty(500, "Internal Server Error"),
        HANGUP => Reply::Hangup,
        DETAILED => Reply::Error(403, "Forbidden", DETAILED_ANSWER.to_owned()),
        DOUBLED => Reply::Error(403, "Forbidden", DOUBLED_ANSWER.to_owned()),
        _ => Reply::Error(
            404,
            "Not Found",
            format!(
                "{{\"path\":\"{path}\",\"errorMessage\":\"Couldn't find any profile with name {name}\"}}"
            ),
        ),
    }
}

fn profiles_by_names(body: &str) -> Reply {
    let names: Vec<String> = serde_json::from_str(body).unwrap_or_default();
    if names.contains(&OUTAGE.to_lowercase()) {
        return Reply::Empty(500, "Internal Server Error");
    }
    let found: Vec<String> = names
        .iter()
        .filter(|name| !name.starts_with(UNKNOWN_PREFIX))
        .map(|name| {
            let mut letters = name.chars();
            let proper: String = letters
                .next()
                .into_iter()
                .flat_map(char::to_uppercase)
                .chain(letters)
                .collect();
            format!(
                "{{\"id\":\"{:032x}\",\"name\":\"{proper}\"}}",
                profile_id(&proper)
            )
        })
        .collect();
    Reply::Json(format!("[{}]", found.join(",")))
}

fn profile_by_id(id: &str) -> Reply {
    if id == format!("{:032x}", profile_id(PREMIUM)) {
        return Reply::Json(joined_profile(PREMIUM));
    }
    if id == format!("{:032x}", profile_id(OUTAGE)) {
        return Reply::Empty(500, "Internal Server Error");
    }
    Reply::Empty(204, "No Content")
}

fn filter_request(path: &str, headers: &[(String, String)], body: &str) -> String {
    let shown: Vec<String> = FILTER_HEADERS
        .iter()
        .map(|wanted| {
            let value = headers
                .iter()
                .find(|(name, _)| name == wanted)
                .map_or("", |(_, value)| value);
            format!("{wanted}={value}")
        })
        .collect();
    format!("POST {path} {} {body}", shown.join(" "))
}

fn filter_verdict(body: &str) -> Reply {
    let request: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let text = request["text"].as_str().unwrap_or_default();
    if text.contains(FILTER_OUTAGE) {
        return Reply::Empty(500, "Internal Server Error");
    }
    if text.contains(FILTER_SILENT) {
        return Reply::Empty(204, "No Content");
    }
    if text.contains(FILTER_GARBLED) {
        return Reply::Json("{not json".to_owned());
    }
    if text.contains(BANNED_TEXT) {
        return Reply::Json("{\"response\":false}".to_owned());
    }
    let Some(start) = text.find(SWEAR) else {
        return Reply::Json("{\"response\":true}".to_owned());
    };
    let first = text[..start].encode_utf16().count();
    let hashes: Vec<String> = (first..first + SWEAR.len())
        .map(|index| index.to_string())
        .collect();
    Reply::Json(format!(
        "{{\"response\":false,\"hashed\":\"masked\",\"hashes\":[{}]}}",
        hashes.join(",")
    ))
}

fn masked_request(path: &str, arguments: &[(&str, &str)]) -> String {
    let shown: Vec<String> = arguments
        .iter()
        .map(|(key, value)| {
            let value = if *key == "serverId" { MASKED } else { value };
            format!("{key}={value}")
        })
        .collect();
    format!("{path}?{}", shown.join("&"))
}

pub fn compare_requests(vanilla_requests: &[String], our_requests: &[String]) -> Vec<String> {
    if vanilla_requests == our_requests {
        return Vec::new();
    }
    vec![format!(
        "the services got different requests\n  vanilla {vanilla_requests:?}\n  ours    {our_requests:?}"
    )]
}
