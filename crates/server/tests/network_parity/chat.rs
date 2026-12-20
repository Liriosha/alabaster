use std::net::SocketAddr;

use calcite_data::packets::play::serverbound;
use calcite_protocol::configuration;
use calcite_protocol::play::{self, ChatMessage, LastSeenUpdate};

use super::join::{Session, information};
use super::scenario::{Script, compare_scenarios};
use super::waits::{KICK as KICK_WAIT, STEP};

pub const TALKER: &str = "Talker";
pub const RUDE: &str = "Rude";
pub const QUIET: &str = "Quiet";
pub const SPAMMER: &str = "Spammer";
pub const CONFUSED: &str = "Confused";
pub const UNSYNCED: &str = "Unsynced";
pub const HASTY: &str = "Hasty";
pub const MUFFLED: &str = "Muffled";
pub const ABRUPT: &str = "Abrupt";
const REQUEST_STATS: i32 = 1;
const EMPTY_CHECKSUM: i8 = 1;
const IGNORED_CHECKSUM: i8 = 0;
const WRONG_CHECKSUM: i8 = 5;
const SYSTEM_ONLY: i32 = 1;
const HIDDEN: i32 = 2;
const SPAM_MESSAGES: usize = 11;
pub const SPAM_ECHO: &str = "<Spammer> spam ";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    let scenarios: [(&str, Script); 9] = [
        (TALKER, talk),
        (RUDE, rude),
        (QUIET, quiet),
        (SPAMMER, spam),
        (CONFUSED, acknowledge_unknown),
        (UNSYNCED, wrong_checksum),
        (HASTY, advance_window),
        (MUFFLED, hidden_before_stats),
        (ABRUPT, kicked_before_stats),
    ];
    compare_scenarios((vanilla, None), (ours, None), "chat", &scenarios)
}

fn message(text: &str, acknowledged: u32, checksum: i8) -> Vec<u8> {
    play::chat(&ChatMessage {
        message: text.to_owned(),
        timestamp: 0,
        salt: 0,
        signature: None,
        last_seen: LastSeenUpdate {
            offset: 0,
            acknowledged,
            checksum,
        },
    })
}

fn visibility(chat_visibility: i32) -> Vec<u8> {
    let mut changed = information();
    changed.chat_visibility = chat_visibility;
    let mut packet = configuration::client_information(&changed).expect("short");
    packet[0] = serverbound::CLIENT_INFORMATION as u8;
    packet
}

fn talk(session: &mut Session) {
    session.step(
        "say hello",
        &[message("Hello there!", 0, EMPTY_CHECKSUM)],
        STEP,
    );
    session.step(
        "ignore checksum",
        &[message("No checksum", 0, IGNORED_CHECKSUM)],
        STEP,
    );
    session.step("acknowledge nothing", &[play::chat_ack(0)], STEP);
    let unicode = "caf\u{e9} \u{1f600} 'quoted' <tag> %s %1$s";
    session.step("unicode", &[message(unicode, 0, EMPTY_CHECKSUM)], STEP);
}

fn rude(session: &mut Session) {
    session.step(
        "section sign",
        &[message("bad \u{a7}c red", 0, EMPTY_CHECKSUM)],
        KICK_WAIT,
    );
}

fn quiet(session: &mut Session) {
    session.step("system chat only", &[visibility(SYSTEM_ONLY)], STEP);
    session.step(
        "talk unheard",
        &[message("Can anyone hear me?", 0, EMPTY_CHECKSUM)],
        STEP,
    );
    session.step("hide chat", &[visibility(HIDDEN)], STEP);
    session.step(
        "talk hidden",
        &[message("Still here", 0, EMPTY_CHECKSUM)],
        STEP,
    );
}

fn spam(session: &mut Session) {
    let burst: Vec<Vec<u8>> = (0..SPAM_MESSAGES)
        .map(|index| message(&format!("spam {index}"), 0, EMPTY_CHECKSUM))
        .collect();
    session.transcript.hide_player_chat = true;
    session.step("burst", &burst, KICK_WAIT);
}

fn acknowledge_unknown(session: &mut Session) {
    session.step(
        "acknowledge",
        &[message("Seen it", 1, EMPTY_CHECKSUM)],
        KICK_WAIT,
    );
}

fn wrong_checksum(session: &mut Session) {
    session.step(
        "wrong checksum",
        &[message("Desync", 0, WRONG_CHECKSUM)],
        KICK_WAIT,
    );
}

fn advance_window(session: &mut Session) {
    session.step("advance", &[play::chat_ack(1)], KICK_WAIT);
}

fn hidden_before_stats(session: &mut Session) {
    session.step("hide chat", &[visibility(HIDDEN)], STEP);
    let batch = [
        play::client_command(REQUEST_STATS),
        message("Anyone?", 0, EMPTY_CHECKSUM),
    ];
    session.step("asks its stats and talks hidden in one write", &batch, STEP);
}

fn kicked_before_stats(session: &mut Session) {
    let batch = [
        play::client_command(REQUEST_STATS),
        message("bad \u{a7}c red", 0, EMPTY_CHECKSUM),
    ];
    session.step(
        "asks its stats and sends a section sign in one write",
        &batch,
        KICK_WAIT,
    );
}
