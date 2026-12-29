use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, ActionRequest, ClickInput, ItemAction, MovePlayer};

use super::clicks::{click, clicks, creative_slot};
use super::commands::run;
use super::drops::picks_up;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;
use ClickInput::{Pickup, Throw};

const OUTSIDE: i16 = -999;
const PICKUP_WAIT: Duration = Duration::from_millis(2600);
const CREATIVE_DROPS_APART: Duration = Duration::from_millis(1200);
const LOOKING_DOWN: [f32; 2] = [0.0, 90.0];

const SETUP: &[&str] = &[
    "clear",
    "item replace entity @s hotbar.0 with stone 10",
    "item replace entity @s inventory.0 with dirt 5",
    "item replace entity @s inventory.1 with sand 3",
    "item replace entity @s inventory.2 with gravel 4",
    "item replace entity @s inventory.3 with oak_log 2",
    "scoreboard objectives add dropped minecraft.dropped:minecraft.stone",
    "scoreboard objectives add drops minecraft.custom:minecraft.drop",
    "scoreboard objectives setdisplay sidebar dropped",
    "scoreboard objectives setdisplay list drops",
];

fn action(session: &mut Session, label: &str, action: ItemAction) {
    let request = ActionRequest {
        action,
        position: 0,
        direction: 0,
        sequence: 0,
    };
    session.step(label, &[play::player_action(&request)], STEP);
}

fn settle(session: &mut Session, label: &str) {
    session.awaiting(label, &[], picks_up, STEP);
}

fn look_down(session: &mut Session) {
    let movement = MovePlayer {
        position: None,
        rotation: Some(LOOKING_DOWN),
        on_ground: true,
        horizontal_collision: false,
    };
    session.step(
        "look down",
        &[play::move_player(&movement), play::client_tick_end()],
        STEP,
    );
}

fn dropping(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    look_down(session);
    action(session, "drop one", ItemAction::DropItem);
    settle(session, "pick up one");
    action(session, "drop all", ItemAction::DropAllItems);
    settle(session, "pick up all");
    clicks(session, &[click("throw one dirt", 9, 0, Throw, &[], "")]);
    settle(session, "pick up dirt");
    clicks(session, &[click("throw all sand", 10, 1, Throw, &[], "")]);
    settle(session, "pick up sand");
    clicks(
        session,
        &[
            click("pick up gravel", 11, 0, Pickup, &[], ""),
            click("drop one gravel outside", OUTSIDE, 1, Pickup, &[], ""),
            click("throw while carrying", 12, 0, Throw, &[], ""),
        ],
    );
    settle(session, "pick up one gravel");
    clicks(
        session,
        &[click(
            "drop the gravel outside",
            OUTSIDE,
            0,
            Pickup,
            &[],
            "",
        )],
    );
    settle(session, "pick up gravel");
    clicks(
        session,
        &[
            click("pick up logs", 12, 0, Pickup, &[], ""),
            click("log into grid", 1, 1, Pickup, &[], ""),
            click("logs back", 12, 0, Pickup, &[], ""),
            click("throw every plank", 0, 1, Throw, &[], ""),
        ],
    );
    settle(session, "pick up planks");
    run(session, &["gamemode creative"]);
    creative_slot(session, "creative drop", -1, "diamond 2");
    creative_slot(session, "creative drop from another slot", -5, "emerald 1");
    session.awaiting(
        "pick up creative drops",
        &[],
        picks_up,
        CREATIVE_DROPS_APART,
    );
    run(session, &["gamemode spectator"]);
    action(session, "spectator drop", ItemAction::DropItem);
    run(
        session,
        &[
            "gamemode survival",
            "give @s cobblestone 2304",
            "item replace entity @s inventory.4 with apple 3",
        ],
    );
    clicks(session, &[click("pick up apples", 13, 0, Pickup, &[], "")]);
    run(
        session,
        &["item replace entity @s inventory.4 with cobblestone"],
    );
    session.step(
        "close into a full inventory",
        &[play::container_close(0)],
        STEP,
    );
    session.step("apples stay down", &[], PICKUP_WAIT);
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "inventory drops",
        &[(OPERATOR, dropping)],
    )
}
