use std::net::SocketAddr;

use calcite_data::Direction;

use super::commands::run;
use super::interaction::{Sequence, select};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const SIDE: f32 = 0.5;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "fill 4 -60 4 4 -59 4 stone",
    "tp @s 4.5 -58 4.5 0 60",
    "setblock 4 -60 6 cauldron",
    "setblock 2 -60 6 water_cauldron[level=3]",
    "setblock 3 -60 7 cauldron",
    "fill 5 -59 5 7 -58 7 glass",
    "setblock 6 -59 6 water",
    "setblock 6 -60 6 cauldron",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "cauldrons",
        &[(OPERATOR, use_cauldrons)],
    )
}

fn hold(session: &mut Session, item: &str) {
    run(
        session,
        &[&format!(
            "item replace entity @s weapon.mainhand with {item}"
        )],
    );
}

fn use_on(session: &mut Session, operator: &Sequence, label: &str, pos: [i32; 3]) {
    session.step(
        label,
        &[operator.place_beside(pos, Direction::North, SIDE)],
        STEP,
    );
}

fn pour(session: &mut Session, operator: &Sequence, slot: i16, label: &str, pos: [i32; 3]) {
    session.step(
        label,
        &[
            select(slot),
            operator.place_beside(pos, Direction::North, SIDE),
            select(0),
        ],
        STEP,
    );
}

fn use_cauldrons(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let operator = Sequence::default();
    let (bare, water, other, drowned) = ([4, -60, 6], [2, -60, 6], [3, -60, 7], [6, -60, 6]);
    run(session, SETUP);
    hold(session, "water_bucket");
    use_on(session, &operator, "pours water", bare);
    use_on(session, &operator, "takes the water back", bare);
    hold(session, "bucket");
    use_on(
        session,
        &operator,
        "fills nothing from an empty cauldron",
        bare,
    );
    hold(session, "glass_bottle 4");
    use_on(session, &operator, "fills a bottle", water);
    use_on(session, &operator, "fills another bottle", water);
    use_on(session, &operator, "fills the last bottle", water);
    use_on(session, &operator, "finds no water", water);
    run(session, &["setblock 3 -60 7 water_cauldron[level=2]"]);
    hold(session, "bucket");
    use_on(session, &operator, "can't take a partial cauldron", other);
    pour(
        session,
        &operator,
        1,
        "pours a bottle into an empty cauldron",
        water,
    );
    pour(session, &operator, 2, "pours a bottle back", water);
    pour(session, &operator, 3, "pours the last bottle back", water);
    hold(session, "glass_bottle");
    use_on(session, &operator, "fills a bottle again", water);
    run(session, &["setblock 3 -60 7 water_cauldron[level=3]"]);
    use_on(session, &operator, "can't pour into a full cauldron", other);
    run(session, &["setblock 2 -60 6 water_cauldron[level=3]"]);
    hold(session, "leather_helmet[dyed_color=255]");
    use_on(session, &operator, "washes a helmet", water);
    use_on(session, &operator, "finds nothing to wash", water);
    hold(
        session,
        "white_banner[banner_patterns=[{pattern:\"stripe_top\",color:\"red\"},{pattern:\"cross\",color:\"blue\"}]]",
    );
    use_on(session, &operator, "washes a banner layer", water);
    hold(session, "red_shulker_box");
    use_on(session, &operator, "washes a shulker box", water);
    hold(session, "lava_bucket");
    use_on(session, &operator, "pours lava", bare);
    hold(session, "bucket");
    use_on(session, &operator, "takes the lava back", bare);
    hold(session, "powder_snow_bucket");
    use_on(session, &operator, "pours powder snow", bare);
    hold(session, "bucket 2");
    use_on(session, &operator, "takes the snow back", bare);
    hold(session, "lava_bucket");
    use_on(session, &operator, "can't pour lava under water", drowned);
    run(
        session,
        &["gamemode creative", "setblock 4 -60 6 cauldron", "clear @s"],
    );
    hold(session, "water_bucket");
    use_on(session, &operator, "pours water in creative", bare);
    hold(session, "bucket");
    use_on(session, &operator, "takes water in creative", bare);
    run(session, &["setblock 2 -60 6 water_cauldron[level=3]"]);
    hold(
        session,
        "white_banner[banner_patterns=[{pattern:\"stripe_top\",color:\"red\"}]]",
    );
    use_on(session, &operator, "washes a banner in creative", water);
}
