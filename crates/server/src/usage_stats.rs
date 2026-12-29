use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::services::http;
use crate::{consent, log, system_info};

const ENDPOINT: Option<&str> = option_env!("CALCITE_STATS_URL");
const USAGE_PATH: &str = "/usage";
const CRASH_PATH: &str = "/crash";
const FIRST_REPORT: Duration = Duration::from_secs(5 * 60);
const REPORT_EVERY: Duration = Duration::from_secs(30 * 60);
const TIMEOUT: Duration = Duration::from_secs(5);
const SESSION_BYTES: usize = 8;
const KILOBYTES_PER_MEGABYTE: u64 = 1024;
const NANOS_PER_MILLI: f64 = 1_000_000.0;
const THREAD: &str = "Usage stats";
const FAILED: &str = "Could not send usage stats";

static WARNED: AtomicBool = AtomicBool::new(false);

pub struct Snapshot {
    pub players: usize,
    pub entities: usize,
    pub tick_nanos: u64,
}

pub struct CrashFacts<'a> {
    pub description: &'a str,
    pub thread: &'a str,
    pub location: &'a str,
}

pub struct UsageStats {
    endpoint: &'static str,
    session: String,
    next: Instant,
}

impl UsageStats {
    pub fn start() -> Option<UsageStats> {
        let endpoint = ENDPOINT.filter(|_| consent::usage_stats())?;
        let mut bytes = [0u8; SESSION_BYTES];
        getrandom::fill(&mut bytes).ok()?;
        let session = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        Some(UsageStats {
            endpoint,
            session,
            next: Instant::now() + FIRST_REPORT,
        })
    }

    pub fn due(&self, now: Instant) -> bool {
        now >= self.next
    }

    pub fn send(&mut self, now: Instant, snapshot: Snapshot) {
        self.next = now + REPORT_EVERY;
        let body = json!({
            "session": self.session,
            "build": system_info::build(),
            "os": system_info::distribution(),
            "arch": std::env::consts::ARCH,
            "cores": system_info::cores(),
            "memory_mb": system_info::resident_kilobytes() / KILOBYTES_PER_MEGABYTE,
            "players": snapshot.players,
            "entities": snapshot.entities,
            "tick_ms": snapshot.tick_nanos as f64 / NANOS_PER_MILLI,
            "uptime_s": system_info::uptime().as_secs(),
        });
        let endpoint = self.endpoint;
        let spawned = thread::Builder::new()
            .name(THREAD.to_owned())
            .spawn(move || {
                if let Err(error) = post(&format!("{endpoint}{USAGE_PATH}"), &body) {
                    warn_once(&error);
                }
            });
        if let Err(error) = spawned {
            warn_once(&error.to_string());
        }
    }
}

pub fn available() -> bool {
    ENDPOINT.is_some()
}

pub fn crash_wanted() -> bool {
    available() && consent::crash_reports()
}

pub fn send_crash(facts: &CrashFacts) -> Result<(), String> {
    let Some(endpoint) = ENDPOINT.filter(|_| consent::crash_reports()) else {
        return Ok(());
    };
    let body = json!({
        "build": system_info::build(),
        "description": facts.description,
        "thread": facts.thread,
        "location": facts.location,
    });
    post(&format!("{endpoint}{CRASH_PATH}"), &body)
}

fn post(endpoint: &str, body: &Value) -> Result<(), String> {
    let response = http::agent(TIMEOUT, TIMEOUT)
        .post(endpoint)
        .header("Content-Type", "application/json")
        .send(body.to_string().as_bytes())
        .map_err(|error| error.to_string())?;
    let status = response.status();
    if status.is_success() {
        Ok(())
    } else {
        Err(format!("the stats server answered {status}"))
    }
}

fn warn_once(error: &str) {
    if !WARNED.swap(true, Ordering::Relaxed) {
        log::warn_from(THREAD, &format!("{FAILED}: {error}"));
    }
}
