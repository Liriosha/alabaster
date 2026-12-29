use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::launch::STDOUT_LOG;

const TIME_PREFIX: usize = 11;
const STACK_FRAME: &str = "\tat ";
const REMOTE_THREADS: [&str; 4] = ["[RCON", "[Query", "[Management", "[Download-"];
const MAIN_THREAD: &str = "[main/";
const MAIN_TOPICS: [&str; 5] = ["json RPC", "Json-RPC", "TLS", "Failed to start", "keystore"];
const SERVER_THREAD: &str = "[Server thread/";
const SERVER_TOPICS: [&str; 7] = [
    "RCON",
    "remote control",
    "GS4",
    "Query",
    "Thread ",
    "System chat",
    "RPC Connection",
];
const PORT_HOSTS: [&str; 2] = ["127.0.0.1:", "localhost:"];

pub fn compare(vanilla: &Path, ours: &Path) -> Vec<String> {
    let (vanilla, ours) = (by_thread(vanilla), by_thread(ours));
    let threads: Vec<&String> = vanilla.keys().chain(ours.keys()).collect();
    let mut failures = Vec::new();
    for thread in threads {
        let (left, right) = (vanilla.get(thread), ours.get(thread));
        if left != right
            && !failures
                .iter()
                .any(|failure: &String| failure.contains(thread.as_str()))
        {
            let show = |side: Option<&Vec<String>>| {
                side.map_or_else(|| "nothing".to_owned(), |records| records.join("\n    "))
            };
            failures.push(format!(
                "the console of {thread} differs\n  vanilla:\n    {}\n  ours:\n    {}",
                show(left),
                show(right)
            ));
        }
    }
    failures
}

fn by_thread(dir: &Path) -> BTreeMap<String, Vec<String>> {
    let text = fs::read_to_string(dir.join(STDOUT_LOG)).unwrap_or_default();
    let mut threads: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut last: Option<String> = None;
    for line in text.lines() {
        if !is_record(line) {
            if !line.starts_with(STACK_FRAME)
                && let Some(thread) = &last
                && let Some(record) = threads
                    .get_mut(thread)
                    .and_then(|records| records.last_mut())
            {
                record.push('\n');
                record.push_str(line);
            }
            continue;
        }
        let record = &line[TIME_PREFIX..];
        let Some(thread) = record.split_once('/').map(|(thread, _)| thread.to_owned()) else {
            continue;
        };
        let kept = REMOTE_THREADS
            .iter()
            .any(|prefix| thread.starts_with(prefix))
            || (record.starts_with(SERVER_THREAD)
                && SERVER_TOPICS.iter().any(|topic| record.contains(topic)))
            || (record.starts_with(MAIN_THREAD)
                && MAIN_TOPICS.iter().any(|topic| record.contains(topic)));
        last = kept.then(|| thread.clone());
        if kept {
            threads.entry(thread).or_default().push(
                PORT_HOSTS
                    .iter()
                    .fold(record.to_owned(), |record, host| masked_port(&record, host)),
            );
        }
    }
    threads
}

fn masked_port(record: &str, host: &str) -> String {
    let Some(start) = record.find(host).map(|index| index + host.len()) else {
        return record.to_owned();
    };
    let end = record[start..]
        .find(|character: char| !character.is_ascii_digit())
        .map_or(record.len(), |offset| start + offset);
    format!("{}<port>{}", &record[..start], &record[end..])
}

fn is_record(line: &str) -> bool {
    let bytes = line.as_bytes();
    bytes.len() > TIME_PREFIX
        && bytes[0] == b'['
        && bytes[3] == b':'
        && bytes[6] == b':'
        && bytes[9] == b']'
        && bytes[10] == b' '
}
