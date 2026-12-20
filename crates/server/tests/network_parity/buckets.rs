use std::net::SocketAddr;
use std::time::Duration;

use super::commands::run;
use super::interaction::{MAIN_HAND, OFF_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const LAVA_SETTLE: Duration = Duration::from_millis(3500);
const SOUTH_DOWN: [f32; 2] = [0.0, 60.0];
const EAST_DOWN: [f32; 2] = [-90.0, 60.0];
const UP: [f32; 2] = [0.0, -90.0];

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "fill 4 -60 4 4 -59 4 stone",
    "tp @s 4.5 -58 4.5 0 60",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "buckets",
        &[(OPERATOR, fill_and_empty)],
    )
}

fn fill_and_empty(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let operator = Sequence::default();
    run(session, SETUP);
    hand(session, "water_bucket");
    use_item(session, &operator, "empties water", SOUTH_DOWN, SETTLE);
    use_item(
        session,
        &operator,
        "takes the water back",
        SOUTH_DOWN,
        SETTLE,
    );
    use_item(session, &operator, "empties it again", SOUTH_DOWN, SETTLE);
    use_item(
        session,
        &operator,
        "fills from the source",
        SOUTH_DOWN,
        SETTLE,
    );
    use_item(session, &operator, "aims at the sky", UP, SETTLE);
    hand(session, "bucket");
    use_item(
        session,
        &operator,
        "finds nothing to fill",
        SOUTH_DOWN,
        SETTLE,
    );
    hand(session, "bucket 3");
    run(session, &["setblock 4 -60 6 water"]);
    use_item(
        session,
        &operator,
        "fills one of a stack",
        SOUTH_DOWN,
        SETTLE,
    );
    run(session, &["setblock 4 -60 6 oak_slab"]);
    hand(session, "water_bucket");
    use_item(session, &operator, "waterlogs a slab", SOUTH_DOWN, SETTLE);
    hand(session, "bucket");
    use_item(session, &operator, "drains the slab", SOUTH_DOWN, SETTLE);
    run(session, &["setblock 4 -60 6 air"]);
    hand(session, "lava_bucket");
    use_item(session, &operator, "empties lava", EAST_DOWN, LAVA_SETTLE);
    hand(session, "bucket");
    use_item(
        session,
        &operator,
        "takes the lava back",
        EAST_DOWN,
        LAVA_SETTLE,
    );
    run(session, &["gamemode creative"]);
    hand(session, "water_bucket");
    use_item(
        session,
        &operator,
        "empties in creative",
        SOUTH_DOWN,
        SETTLE,
    );
    hand(session, "bucket");
    use_item(session, &operator, "fills in creative", SOUTH_DOWN, SETTLE);
    use_item(
        session,
        &operator,
        "fills again in creative",
        SOUTH_DOWN,
        SETTLE,
    );
    run(session, &["setblock 4 -60 6 water"]);
    hand(session, "glass_bottle");
    use_item(
        session,
        &operator,
        "fills a bottle in creative",
        SOUTH_DOWN,
        SETTLE,
    );
    run(session, &["gamemode survival", "clear @s potion"]);
    hand(session, "glass_bottle 2");
    use_item(
        session,
        &operator,
        "fills one of two bottles",
        SOUTH_DOWN,
        SETTLE,
    );
    use_item(
        session,
        &operator,
        "fills the last bottle",
        SOUTH_DOWN,
        SETTLE,
    );
    hand(session, "glass_bottle");
    use_item(session, &operator, "aims a bottle at the sky", UP, SETTLE);
    run(
        session,
        &[
            "setblock 4 -59 6 light",
            "item replace entity @s weapon.offhand with water_bucket",
        ],
    );
    hand(session, "light");
    session.step(
        "empties the off hand at a light block it can see",
        &[operator.use_item(OFF_HAND, SOUTH_DOWN)],
        SETTLE,
    );
    run(
        session,
        &[
            "item replace entity @s weapon.offhand with air",
            "fill 4 -61 5 4 -59 8 air replace water",
            "setblock 4 -59 6 air",
        ],
    );
}

fn hand(session: &mut Session, item: &str) {
    run(
        session,
        &[&format!(
            "item replace entity @s weapon.mainhand with {item}"
        )],
    );
}

fn use_item(
    session: &mut Session,
    operator: &Sequence,
    label: &str,
    rotation: [f32; 2],
    quiet: Duration,
) {
    session.step(label, &[operator.use_item(MAIN_HAND, rotation)], quiet);
}
