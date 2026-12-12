use std::env;
use std::net::SocketAddr;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

pub const SERVER_VARIABLE: &str = "CALCITE_CLOCK_SPEED";
const SPEED_VARIABLE: &str = "PARITY_CLOCK";
const REPLAY_SPEED: u32 = 2;

static FAST_SERVERS: Mutex<Vec<(SocketAddr, u32)>> = Mutex::new(Vec::new());

pub fn replay_speed() -> u32 {
    env::var(SPEED_VARIABLE)
        .ok()
        .and_then(|value| value.parse().ok())
        .filter(|speed| *speed > 0)
        .unwrap_or(REPLAY_SPEED)
}

pub fn speed_up(address: SocketAddr, speed: u32) {
    FAST_SERVERS
        .lock()
        .expect("no clock lookup panicked")
        .push((address, speed));
}

pub fn speed(address: SocketAddr) -> u32 {
    FAST_SERVERS
        .lock()
        .expect("no clock lookup panicked")
        .iter()
        .find(|(fast, _)| *fast == address)
        .map_or(1, |(_, speed)| *speed)
}

pub fn scaled(address: SocketAddr, wait: Duration) -> Duration {
    wait / speed(address)
}

pub fn rest(address: SocketAddr, wait: Duration) {
    thread::sleep(scaled(address, wait));
}
