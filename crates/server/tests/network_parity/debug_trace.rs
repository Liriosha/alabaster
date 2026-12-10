use std::fs;
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

use calcite_protocol::play;

use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETTLE: Duration = Duration::from_millis(1100);
const TRACES: &str = "debug";
const TRACE_PREFIX: &str = "debug-trace-";
const TRACE_SUFFIX: &str = ".txt";
const COMMANDS: &[&str] = &[
    "debug stop",
    "debug function trace:outer",
    "debug function #trace:all",
    "debug function trace:macro",
    "debug function trace:nope",
    "return run debug function trace:inner",
    "execute as @a run debug function trace:inner",
    "debug start",
    "debug start",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "debug-trace",
        &[(OPERATOR, trace)],
    )
}

fn trace(session: &mut Session) {
    for command in COMMANDS {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
}

pub fn compare_traces(vanilla: &Path, ours: &Path) -> Vec<String> {
    let (vanilla, ours) = (traces(vanilla), traces(ours));
    if vanilla == ours {
        return Vec::new();
    }
    vec![format!(
        "debug traces differ\n  vanilla: {vanilla:?}\n  ours:    {ours:?}"
    )]
}

fn traces(server: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(server.join(TRACES)) else {
        return Vec::new();
    };
    let mut traces: Vec<String> = entries
        .flatten()
        .filter_map(|entry| fs::read_to_string(entry.path()).ok())
        .collect();
    traces.sort();
    traces
}

pub fn masked_trace_name(record: &str) -> String {
    let Some(start) = record.find(TRACE_PREFIX) else {
        return record.to_owned();
    };
    let Some(length) = record[start..].find(TRACE_SUFFIX) else {
        return record.to_owned();
    };
    format!(
        "{}{TRACE_PREFIX}masked{}",
        &record[..start],
        &record[start + length..]
    )
}
