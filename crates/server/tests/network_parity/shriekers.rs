use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;

use super::commands::run;
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const SIDE: f32 = 0.5;
const SETTLING: Duration = Duration::from_secs(3);
const SHRIEKING: Duration = Duration::from_secs(6);
const COOLING: Duration = Duration::from_secs(11);
const AGAINST: [i32; 3] = [-20, -60, 6];
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule block_drops false",
    "difficulty normal",
    "tp @s -24 -60 2",
    "gamemode survival @s",
    "setblock -20 -60 6 stone",
    "setblock -16 -60 6 sculk_sensor",
    "setblock -16 -60 9 sculk_shrieker",
    "item replace entity @s weapon.mainhand with stone 64",
];
const SUMMONING: &[&str] = &["setblock -16 -60 9 sculk_shrieker[can_summon=true]"];
const PEACEFUL: &[&str] = &["difficulty peaceful"];
const CLEAR_EFFECTS: &[&str] = &["effect clear @s"];
const SATED: &[&str] = &["difficulty normal", "effect give @s saturation 1 10"];
const RANDOM_POSITION_SOUNDS: [&str; 6] = [
    "minecraft:entity.creaking.spawn",
    "minecraft:entity.warden.nearby_close",
    "minecraft:entity.warden.nearby_closer",
    "minecraft:entity.warden.nearby_closest",
    "minecraft:entity.warden.listening_angry",
    "minecraft:entity.generic.burn",
];

pub fn random_position(event: &str) -> bool {
    RANDOM_POSITION_SOUNDS.contains(&event)
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "shriekers",
        &[(OPERATOR, shriek)],
    )
}

fn place(session: &mut Session, operator: &Sequence, label: &str, face: Direction) {
    session.step(label, &[operator.place_beside(AGAINST, face, SIDE)], STEP);
}

fn shriek(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let operator = Sequence::default();
    run(session, SETUP);
    session.listen("the blocks settle", SETTLING);
    place(
        session,
        &operator,
        "places a block the sensor hears",
        Direction::North,
    );
    session.listen("the shrieker shrieks without warning anyone", SHRIEKING);
    run(session, SUMMONING);
    session.listen("the summoning shrieker settles", SETTLING);
    place(session, &operator, "places a block again", Direction::South);
    session.listen("the shrieker warns, then replies and darkens", SHRIEKING);
    place(
        session,
        &operator,
        "places a block during the cooldown",
        Direction::West,
    );
    session.listen("the cooling player makes no warning", SHRIEKING);
    session.listen("the cooldown runs out", COOLING);
    place(
        session,
        &operator,
        "places a block after the cooldown",
        Direction::East,
    );
    session.listen("the second warning replies closer", SHRIEKING);
    run(session, PEACEFUL);
    place(session, &operator, "places a block in peace", Direction::Up);
    session.listen("a peaceful shrieker shrieks without warning", SHRIEKING);
    run(session, SATED);
    session.listen("the player's saturation fills up", SETTLING);
    run(session, CLEAR_EFFECTS);
}
