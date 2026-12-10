use std::fs;
use std::path::Path;

const PROBES: &str = "probes";
const EVENT_LOOPS_PER_CORE: u64 = 2;
const NETWORK_THREADS: [&str; 3] = ["Netty Epoll IO #", "Netty NIO IO #", "Netty Kqueue IO #"];

pub fn record_probes(dir: &Path, accepted: u64) {
    fs::write(dir.join(PROBES), accepted.to_string()).expect("the server folder is writable");
}

pub fn probes(dir: &Path) -> u64 {
    fs::read_to_string(dir.join(PROBES))
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or(0)
}

fn event_loops() -> u64 {
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    (cores as u64 * EVENT_LOOPS_PER_CORE).max(1)
}

pub fn without_probes(record: &str, probes: u64) -> String {
    let Some(thread) = NETWORK_THREADS.iter().find(|thread| {
        record
            .strip_prefix('[')
            .is_some_and(|rest| rest.starts_with(*thread))
    }) else {
        return record.to_owned();
    };
    let digits_start = 1 + thread.len();
    let digits_end = record[digits_start..]
        .find(|character: char| !character.is_ascii_digit())
        .map_or(record.len(), |end| digits_start + end);
    let Ok(number) = record[digits_start..digits_end].parse::<u64>() else {
        return record.to_owned();
    };
    let loops = event_loops();
    let renumbered = (number + loops - probes % loops) % loops;
    format!(
        "{}{renumbered}{}",
        &record[..digits_start],
        &record[digits_end..]
    )
}
