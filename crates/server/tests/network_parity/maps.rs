use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play::{self, ClickInput};

use super::clicks::{Click, click, container_clicks};
use super::commands::{resave_chunks, run};
use super::interaction::{MAIN_HAND, Sequence, select};
use super::item_frames::last_of;
use super::join::Session;
use super::map_crafting;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::sight::{moving, punch, short_view};

const SANDED: &[&str] = &["24 -55 10"];
const SCAN: Duration = Duration::from_millis(2500);
const AHEAD: [f32; 2] = [0.0, 0.0];
const BANNER_FACE: [f32; 3] = [0.5, 0.5, 0.0];
const WHITE_BANNER: [i32; 3] = [6, -60, 6];
const NAMED_BANNER: [i32; 3] = [2, -60, 6];

const VISITOR: &str = "Visitor";
const TABLE: [i32; 3] = [6, -60, 4];
const TABLE_SIDE: [f32; 3] = [0.0, 0.5, 0.5];

const CHART_SETUP: &[&str] = &[
    "clear",
    "gamemode survival",
    "tp @s 4.5 -60 4.5 -90 0",
    "setblock 6 -60 4 cartography_table",
    "item replace entity @s hotbar.1 with paper 2",
    "item replace entity @s hotbar.2 with glass_pane 2",
    "item replace entity @s hotbar.3 with map 2",
    "item replace entity @s weapon.mainhand with map",
];

const CHARTING: &[Click] = &[
    click("picks up the map", 30, 0, ClickInput::Pickup, &[], ""),
    click("puts the map in", 0, 0, ClickInput::Pickup, &[], ""),
    click("picks up paper", 31, 0, ClickInput::Pickup, &[], ""),
    click("puts paper in", 1, 0, ClickInput::Pickup, &[], ""),
    click("takes the scaled map", 2, 0, ClickInput::Pickup, &[], ""),
    click("keeps the scaled map", 34, 0, ClickInput::Pickup, &[], ""),
    click("shifts the paper out", 1, 0, ClickInput::QuickMove, &[], ""),
    click(
        "picks up the scaled map",
        34,
        0,
        ClickInput::Pickup,
        &[],
        "",
    ),
    click("puts the scaled map in", 0, 0, ClickInput::Pickup, &[], ""),
    click("picks up glass", 32, 0, ClickInput::Pickup, &[], ""),
    click("puts glass in", 1, 0, ClickInput::Pickup, &[], ""),
    click(
        "shifts the locked map out",
        2,
        0,
        ClickInput::QuickMove,
        &[],
        "",
    ),
    click("shifts the glass out", 1, 0, ClickInput::QuickMove, &[], ""),
    click("picks up empty maps", 33, 0, ClickInput::Pickup, &[], ""),
    click("puts empty maps in", 1, 0, ClickInput::Pickup, &[], ""),
    click("swaps the locked map in", 0, 8, ClickInput::Swap, &[], ""),
    click("takes two copies", 2, 0, ClickInput::Pickup, &[], ""),
    click("keeps the copies", 35, 0, ClickInput::Pickup, &[], ""),
];
const ITEM_FRAME: &str = "minecraft:item_frame";
const WALL: [i32; 3] = [4, -60, -2];
const WALL_FACE: [f32; 3] = [0.5, 0.5, 1.0];

const FRAME_SETUP: &[&str] = &[
    "clear",
    "gamemode survival",
    "kill @e[type=item]",
    "tp @s 4.5 -60 1.5 180 0",
    "fill 2 -60 -2 6 -59 -2 stone",
    "item replace entity @s hotbar.1 with item_frame",
    "item replace entity @s weapon.mainhand with map",
];

const OPERATOR_SPOT: [f64; 3] = [4.5, -60.0, 4.5];
const VISITOR_SPOT: [f64; 3] = [2.5, -60.0, 2.5];

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "clear",
    "fill 9 -61 -5 17 -50 5 glass hollow",
    "fill 10 -60 -4 16 -51 4 water",
    "fill 1 -63 10 6 -61 14 water",
    "fill -12 -60 -12 -6 -55 -6 stone",
    "fill 20 -61 8 28 -61 14 sand",
    "fill 20 -61 20 30 -61 30 snow_block",
    "tp @s 4.5 -60 4.5 0 0",
    "item replace entity @s weapon.mainhand with map 2",
];

const DOWN: [f32; 2] = [0.0, 90.0];

const EXPLORER_SETUP: &[&str] = &[
    "clear",
    "gamemode survival",
    "tp @s 4.5 -60 4.5 0 0",
    "item replace entity @s hotbar.0 with map",
];
const TO_EXPLORER_MAP: &str = "item modify entity @s hotbar.0 {type:\"minecraft:set_item\",item:\"minecraft:woodland_mansion_map\"}";

pub const NETHER_GROUP: &str = "maps-nether";
const NETHER_SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tick freeze",
    "advancement grant @s only minecraft:nether/explore_nether",
    "execute in minecraft:the_nether run tp @s 0.5 128 0.5 0 0",
    "gamemode survival",
    "clear",
    "item replace entity @s weapon.mainhand with map",
];

const MARKED_MAP: &str = "item replace entity @s weapon.mainhand with filled_map[map_id=0,map_decorations={zeta:{type:\"minecraft:mansion\",x:10d,z:10d,rotation:0f},alpha:{type:\"minecraft:monument\",x:-20d,z:5d,rotation:90f},mid:{type:\"minecraft:red_x\",x:0d,z:-30d,rotation:180f},b:{type:\"minecraft:target_x\",x:25d,z:-5d,rotation:0f},target:{type:\"minecraft:target_point\",x:-8d,z:-8d,rotation:270f}}]";

pub fn compare_nether(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        NETHER_GROUP,
        &[(OPERATOR, fill_in_nether)],
    )
}

fn fill_in_nether(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_map_rotations = true;
    let operator = Sequence::default();
    run(session, NETHER_SETUP);
    session.step("arrives in the Nether", &[play::client_tick_end()], SCAN);
    use_item(session, &operator, "fills a map in the Nether");
    session.step("holds the map", &[play::client_tick_end()], SCAN);
    run(session, &[MARKED_MAP]);
    session.step(
        "holds a map with marks of its own",
        &[play::client_tick_end()],
        SCAN,
    );
    run(
        session,
        &["item replace entity @s weapon.mainhand with water_bucket"],
    );
    session.step(
        "evaporates water",
        &[operator.use_item(MAIN_HAND, DOWN)],
        SCAN,
    );
    run(session, &["clear", "tick unfreeze"]);
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    let mut failures = compare_scenarios(
        (vanilla, None),
        (ours, None),
        "maps",
        &[
            (OPERATOR, fill_and_carry),
            (OPERATOR, chart),
            (OPERATOR, frame),
            (OPERATOR, explore),
            (OPERATOR, map_crafting::craft),
        ],
    );
    failures.extend(compare_parties(
        (vanilla, None),
        (ours, None),
        "maps",
        share,
    ));
    failures
}

fn fill_and_carry(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let operator = Sequence::default();
    run(session, SETUP);
    use_item(session, &operator, "fills one of two empty maps");
    use_item(session, &operator, "fills the last empty map");
    session.step("holds the first map", &[select(1)], SCAN);
    settle(session, "tp @s 72.5 -60 4.5 90 0");
    settle(session, "tp @s 4.5 -60 4.5 -45 0");
    settle(
        session,
        &format!(
            "setblock {} {} {} white_banner",
            WHITE_BANNER[0], WHITE_BANNER[1], WHITE_BANNER[2]
        ),
    );
    settle(
        session,
        &format!(
            "setblock {} {} {} red_banner{{CustomName:\"Base\"}}",
            NAMED_BANNER[0], NAMED_BANNER[1], NAMED_BANNER[2]
        ),
    );
    click_banner(session, &operator, "marks the white banner", WHITE_BANNER);
    click_banner(session, &operator, "marks the named banner", NAMED_BANNER);
    click_banner(session, &operator, "unmarks the white banner", WHITE_BANNER);
    settle(
        session,
        &format!(
            "setblock {} {} {} air",
            NAMED_BANNER[0], NAMED_BANNER[1], NAMED_BANNER[2]
        ),
    );
    run(
        session,
        &[
            "gamemode creative",
            "item replace entity @s weapon.mainhand with map",
        ],
    );
    use_item(session, &operator, "fills a map in creative");
    session.step("holds the second map", &[select(0)], SCAN);
    run(session, &["clear"]);
    resave_chunks(session, SANDED);
}

fn chart(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let operator = Sequence::default();
    run(session, CHART_SETUP);
    use_item(session, &operator, "fills a map to chart");
    session.step(
        "opens the table",
        &[operator.click(MAIN_HAND, TABLE, Direction::West, TABLE_SIDE)],
        SCAN,
    );
    container_clicks(session, CHARTING);
    let container = session.transcript.container;
    session.step(
        "closes the table",
        &[play::container_close(container)],
        SCAN,
    );
    run(session, &["clear"]);
}

fn frame(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let operator = Sequence::default();
    run(session, FRAME_SETUP);
    use_item(session, &operator, "fills a map to frame");
    run(
        session,
        &["item replace entity @s hotbar.2 from entity @s weapon.mainhand"],
    );
    session.step("holds the frame", &[select(1)], SCAN);
    session.step(
        "hangs the frame",
        &[operator.click(MAIN_HAND, WALL, Direction::South, WALL_FACE)],
        SCAN,
    );
    let framed = last_of(session, ITEM_FRAME);
    settle(session, "tp @s 4.5 -60 4.5 180 0");
    session.step("holds the map", &[select(0)], SCAN);
    session.step("frames the map", &[use_on(framed)], SCAN);
    session.step("holds the copy", &[select(2)], SCAN);
    session.step("knocks the map out", &[play::attack(framed), punch()], SCAN);
    run(
        session,
        &[
            "kill @e[type=item]",
            "item replace entity @s hotbar.3 from entity @s hotbar.2",
        ],
    );
    session.step("frames the copy", &[use_on(framed)], SCAN);
    settle(session, "kill @e[type=item_frame]");
    run(session, &["clear", "kill @e[type=item]"]);
}

fn explore(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let operator = Sequence::default();
    run(session, EXPLORER_SETUP);
    session.step("holds the empty map", &[select(0)], SCAN);
    use_item(
        session,
        &operator,
        "fills a map to turn into an explorer map",
    );
    run(
        session,
        &[
            TO_EXPLORER_MAP,
            "item replace entity @s hotbar.2 from entity @s hotbar.0",
        ],
    );
    session.step("holds the explorer map", &[play::client_tick_end()], SCAN);
    settle(session, "tp @s 40.5 -60 4.5 0 0");
    run(
        session,
        &[
            "tp @s 4.5 -60 1.5 180 0",
            "item replace entity @s hotbar.1 with item_frame",
        ],
    );
    session.step("holds the frame", &[select(1)], SCAN);
    session.step(
        "hangs the frame",
        &[operator.click(MAIN_HAND, WALL, Direction::South, WALL_FACE)],
        SCAN,
    );
    let framed = last_of(session, ITEM_FRAME);
    session.step("holds the explorer map", &[select(0)], SCAN);
    session.step("frames the explorer map", &[use_on(framed)], SCAN);
    settle(session, "kill @e[type=item_frame]");
    run(session, &["clear", "kill @e[type=item]"]);
}

fn settle(session: &mut Session, command: &str) {
    session.step(&format!("/{command}"), &[play::chat_command(command)], SCAN);
}

fn use_item(session: &mut Session, operator: &Sequence, label: &str) {
    session.step(label, &[operator.use_item(MAIN_HAND, AHEAD)], SCAN);
}

fn click_banner(session: &mut Session, operator: &Sequence, label: &str, banner: [i32; 3]) {
    session.step(
        label,
        &[operator.click(MAIN_HAND, banner, Direction::North, BANNER_FACE)],
        SCAN,
    );
}

fn command(party: &mut Party<'_>, commands: &[&str]) {
    for line in commands {
        party.step_for(
            OPERATOR,
            &format!("/{line}"),
            &[play::chat_command(line)],
            SCAN,
        );
    }
}

fn watch(party: &mut Party<'_>, label: &str) {
    party.step_for(OPERATOR, label, &[play::client_tick_end()], SCAN);
}

fn share(party: &mut Party<'_>) {
    let operator = Sequence::default();
    party.join(OPERATOR);
    party.confirm_teleports(OPERATOR);
    party.step(OPERATOR, "stands", &moving(Some(OPERATOR_SPOT), None, true));
    party.join(VISITOR);
    party.confirm_teleports(VISITOR);
    party.step(VISITOR, "shortens view", &[short_view()]);
    party.step(VISITOR, "stands", &moving(Some(VISITOR_SPOT), None, true));
    command(
        party,
        &[
            "gamemode survival",
            "clear",
            "item replace entity @s weapon.mainhand with map",
        ],
    );
    party.step_for(
        OPERATOR,
        "fills a map",
        &[operator.use_item(MAIN_HAND, AHEAD)],
        SCAN,
    );
    command(
        party,
        &["item replace entity Visitor hotbar.0 from entity Operator weapon.mainhand"],
    );
    watch(party, "sees the visitor");
    party.leave(VISITOR);
    watch(party, "loses the visitor who left");
}
