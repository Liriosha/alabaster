use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_data::packets::play::serverbound;
use calcite_protocol::configuration;
use calcite_protocol::play::{self, ChatMessage, ClickInput, LastSeenUpdate};

use super::clicks::{click, container_clicks};
use super::client_requests::edit_book;
use super::interaction::{MAIN_HAND, Sequence, select};
use super::join::information;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::signs::SCRIBE;
use super::waits::STEP;

pub const GROUP: &str = "text-filter";
pub const SETTINGS: &str = r#""apiKey":"parity-key","serverId":"parity","hashesToDrop":0"#;
const SIGN: [i32; 3] = [42, -60, 0];
const ANVIL: [i32; 3] = [38, -60, 0];
const SIDE: [f32; 3] = [0.0, 0.5, 0.5];
const MIDDLE: [f32; 3] = [0.5, 0.5, 0.5];
const FRONT: i32 = 1;
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 40.5 -60 0.5 -90 0",
    "setblock 42 -60 0 oak_sign[rotation=4]",
    "setblock 38 -60 0 anvil[facing=west]",
    "clear",
    "item replace entity @s hotbar.0 with writable_book",
    "item replace entity @s hotbar.1 with writable_book",
    "item replace entity @s inventory.0 with iron_sword",
];
const WELCOME: &[&str] = &[
    "tp Scribe 40.5 -60 1.5 -90 0",
    "item replace entity Scribe hotbar.0 with writable_book",
];
const SPOKEN: &[(&str, &str)] = &[
    ("says something harmless", "hello there"),
    ("swears to a player who doesn't filter", "what a darn day"),
];
const FILTERED: &[(&str, &str)] = &[
    ("swears to a player who filters", "another darn day"),
    ("says something banned", "blocked words"),
    ("speaks while the filter fails", "an outage now"),
    ("speaks while the filter answers nothing", "nothing here"),
    ("speaks while the filter answers nonsense", "garbled reply"),
    ("says only a swear word", "darn"),
    ("swears between spaces", " darn "),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, filtered)
}

fn command(party: &mut Party, actor: &str, command: &str) {
    party.step(
        actor,
        &format!("/{command}"),
        &[play::chat_command(command)],
    );
}

fn say(party: &mut Party, actor: &str, label: &str, text: &str) {
    let packet = play::chat(&ChatMessage {
        message: text.to_owned(),
        timestamp: 0,
        salt: 0,
        signature: None,
        last_seen: LastSeenUpdate {
            offset: 0,
            acknowledged: 0,
            checksum: 0,
        },
    });
    party.step(actor, label, &[packet]);
}

fn filtering() -> Vec<u8> {
    let mut changed = information();
    changed.text_filtering = true;
    let mut packet = configuration::client_information(&changed).expect("short");
    packet[0] = serverbound::CLIENT_INFORMATION as u8;
    packet
}

fn filtered(party: &mut Party) {
    party.join(OPERATOR);
    party.session(OPERATOR).transcript.confirm_teleports = true;
    for line in SETUP {
        command(party, OPERATOR, line);
    }
    let operator = Sequence::default();
    let scribe = Sequence::default();
    rename(party, &operator);
    party.join(SCRIBE);
    party.session(SCRIBE).transcript.confirm_teleports = true;
    for line in WELCOME {
        command(party, OPERATOR, line);
    }
    for (label, text) in SPOKEN {
        say(party, OPERATOR, label, text);
    }
    party.step(SCRIBE, "turns on text filtering", &[filtering()]);
    for (label, text) in FILTERED {
        say(party, OPERATOR, label, text);
    }
    say(
        party,
        SCRIBE,
        "swears as a player who filters",
        "darn it all",
    );
    command(party, OPERATOR, "msg Scribe a darn secret");
    write_signs(party, &operator, &scribe);
    write_books(party);
    party.leave(SCRIBE);
    party.leave(OPERATOR);
}

fn rename(party: &mut Party, hand: &Sequence) {
    party.step(OPERATOR, "empties the hand", &[select(8)]);
    party.step(
        OPERATOR,
        "opens the anvil",
        &[hand.click(MAIN_HAND, ANVIL, Direction::Up, SIDE)],
    );
    let session = party.session(OPERATOR);
    container_clicks(
        session,
        &[click(
            "shifts the sword in",
            3,
            0,
            ClickInput::QuickMove,
            &[],
            "",
        )],
    );
    session.step("names it", &[play::rename_item("Darn Blade")], STEP);
    container_clicks(
        session,
        &[
            click("takes the named sword", 2, 0, ClickInput::Pickup, &[], ""),
            click("puts it away", 3, 0, ClickInput::Pickup, &[], ""),
        ],
    );
    let container = session.transcript.container;
    session.step(
        "closes the anvil",
        &[play::container_close(container)],
        STEP,
    );
}

fn write_signs(party: &mut Party, operator: &Sequence, scribe: &Sequence) {
    party.step(
        OPERATOR,
        "opens the sign",
        &[operator.click(MAIN_HAND, SIGN, Direction::West, MIDDLE)],
    );
    party.step(
        OPERATOR,
        "writes the sign",
        &[play::sign_update(
            SIGN,
            &["a darn sign", "blocked", "fine", "nothing"],
            FRONT,
        )],
    );
    command(party, OPERATOR, "data get block 42 -60 0 front_text");
    party.step(SCRIBE, "empties the hand", &[select(8)]);
    party.step(
        SCRIBE,
        "opens the sign",
        &[scribe.click(MAIN_HAND, SIGN, Direction::West, MIDDLE)],
    );
    party.step(
        SCRIBE,
        "writes the sign as a player who filters",
        &[play::sign_update(
            SIGN,
            &["darn again", "", "an outage", "kept"],
            FRONT,
        )],
    );
    command(party, OPERATOR, "data get block 42 -60 0 front_text");
}

fn write_books(party: &mut Party) {
    party.step(OPERATOR, "takes a book", &[select(0)]);
    party.step(
        OPERATOR,
        "writes a book",
        &[edit_book(
            0,
            &["a darn page", "a fine page", "a blocked page", ""],
            None,
        )],
    );
    command(party, OPERATOR, "data get entity @s SelectedItem");
    party.step(OPERATOR, "takes the other book", &[select(1)]);
    party.step(
        OPERATOR,
        "signs a book",
        &[edit_book(1, &["the darn end"], Some("darn title"))],
    );
    command(party, OPERATOR, "data get entity @s SelectedItem");
    party.step(SCRIBE, "takes a book", &[select(0)]);
    party.step(
        SCRIBE,
        "writes a book as a player who filters",
        &[edit_book(0, &["a darn page", "a blocked page"], None)],
    );
    command(party, OPERATOR, "data get entity Scribe SelectedItem");
    party.step(
        SCRIBE,
        "signs it",
        &[edit_book(0, &["a darn end"], Some("a darn title"))],
    );
    command(party, OPERATOR, "data get entity Scribe SelectedItem");
}
