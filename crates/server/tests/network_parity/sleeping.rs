use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play::{self, PlayerAction};

use super::commands::{run, step_ticks};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::{compare_scattered_scenarios, compare_scenarios};
use super::waits::STEP;

const BED_FOOT: [i32; 3] = [2, -60, 0];
const BED_HEAD: [i32; 3] = [3, -60, 0];
const BLOCKED_FOOT: [i32; 3] = [2, -60, 3];
const STRAW_FOOT: [i32; 3] = [2, -60, -3];
const TOP: [f32; 3] = [0.5, 0.5625, 0.5];
const ANY_ENTITY: i32 = 0;
const NIGHT_PASSING: Duration = Duration::from_secs(7);
const WAKING: Duration = Duration::from_secs(1);
pub const HURT_GROUP: &str = "hurt-sleepers";
const HURT_SETUP: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "gamemode survival",
    "tick freeze",
    "weather clear",
    "gamerule natural_health_regeneration false",
    "setblock 2 -60 0 red_bed[facing=east,part=foot]",
    "setblock 3 -60 0 red_bed[facing=east,part=head]",
    "summon armor_stand 6.5 -60 0.5 {UUID:[I;7,7,17,1]}",
    "clear",
];
const BLOWS: [&str; 3] = [
    "damage @s 2 minecraft:generic",
    "damage @s 2 minecraft:mob_attack by 00000007-0000-0007-0000-001100000001",
    "damage @s 2 minecraft:thorns by 00000007-0000-0007-0000-001100000001",
];
const HURT_DONE: &[&str] = &[
    "kill @e[type=armor_stand]",
    "setblock 3 -60 0 air",
    "effect give @s instant_health 1 10",
    "time set 1000",
    "tick unfreeze",
];
pub const BLAST_GROUP: &str = "bed-blasts";
const PERFORM_RESPAWN: i32 = 0;
const ARRIVAL: Duration = Duration::from_secs(3);
const BLAST: Duration = Duration::from_millis(1500);
const END_FOOT: [i32; 3] = [502, 140, 0];
const BLAST_SETUP: &[&str] = &[
    "gamemode creative",
    "clear",
    "execute in minecraft:the_end run forceload add 493 -10 513 10",
];
const TO_END: &str = "execute in minecraft:the_end run tp @s 500.5 140 0.5 -90 0";
const PLATFORM: &[&str] = &["fill 493 139 -10 513 139 10 barrier"];
const END_BED: &[&str] = &[
    "tp @s 500.5 140 0.5 -90 0",
    "setblock 502 140 0 red_bed[facing=east,part=foot]",
    "setblock 503 140 0 red_bed[facing=east,part=head]",
];
const BED_GONE: &[&str] = &[
    "execute if block 502 140 0 air",
    "execute if block 503 140 0 air",
];
const BLAST_DONE: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "execute in minecraft:the_end run fill 493 139 -10 513 139 10 air",
    "execute in minecraft:the_end run forceload remove 493 -10 513 10",
];
const VILLAGER_FOOT: [i32; 3] = [2, -60, 6];
const VILLAGER_BED: &[&str] = &[
    "tp @s 1.5 -60 5.5 -90 0",
    "time set 1000",
    "setblock 2 -60 6 red_bed[facing=east,part=foot,occupied=true]",
    "setblock 3 -60 6 red_bed[facing=east,part=head,occupied=true]",
    r#"summon villager 3.5 -59.3125 6.5 {NoAI:1b,Silent:1b,sleeping_pos:[I;3,-60,6]}"#,
];
const EMPTY_OCCUPIED_BED: &[&str] = &[
    "kill @e[type=villager]",
    "setblock 3 -60 6 red_bed[facing=east,part=head,occupied=true]",
];
const VILLAGER_BED_GONE: &[&str] = &[
    "gamerule block_drops false",
    "fill 2 -60 6 3 -60 6 air",
    "gamerule block_drops true",
];
const BY_THE_BED: &str = "tp @s 2.9 -59.4375 0.5 -90 0";
const BY_THE_STRAW_BED: &str = "tp @s 2.9 -59.75 -2.5 -90 0";

const SETUP: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
    "weather clear",
    "time set 1000",
    "setblock 2 -60 0 red_bed[facing=east,part=foot]",
    "setblock 3 -60 0 red_bed[facing=east,part=head]",
    "setblock 2 -60 3 white_bed[facing=east,part=foot]",
    "setblock 3 -60 3 white_bed[facing=east,part=head]",
    "setblock 3 -59 3 stone",
    "setblock 2 -60 -3 straw_bed[facing=east,part=foot]",
    "setblock 3 -60 -3 straw_bed[facing=east,part=head]",
    "clear",
];

fn use_bed(session: &mut Session, hand: &Sequence, label: &str, pos: [i32; 3]) {
    session.step(
        label,
        &[hand.click(MAIN_HAND, pos, Direction::Up, TOP)],
        STEP,
    );
}

fn leave_bed(session: &mut Session, label: &str) {
    session.step(
        label,
        &[play::player_command(ANY_ENTITY, PlayerAction::StopSleeping)],
        STEP,
    );
}

fn sleeping(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    let hand = Sequence::default();
    use_bed(session, &hand, "uses the bed by day", BED_FOOT);
    use_bed(session, &hand, "uses the blocked bed", BLOCKED_FOOT);
    run(session, &["tp @s -2.5 -60 0.5 -90 0"]);
    use_bed(session, &hand, "uses the bed from too far", BED_FOOT);
    run(session, &[BY_THE_BED, "time set 18000"]);
    use_bed(session, &hand, "lies down at night", BED_FOOT);
    use_bed(session, &hand, "uses the bed while asleep", BED_HEAD);
    session.listen("sleeps through the night", NIGHT_PASSING);
    run(session, &["data get entity @s SleepTimer"]);
    run(session, &[BY_THE_BED, "time set 18000"]);
    use_bed(session, &hand, "lies down again", BED_HEAD);
    leave_bed(session, "leaves the bed");
    leave_bed(session, "leaves the bed while awake");
    run(session, &[BY_THE_BED]);
    use_bed(session, &hand, "lies down once more", BED_FOOT);
    run(session, &["time set 1000"]);
    step_ticks(session, 1);
    run(session, &[BY_THE_BED, "time set 18000"]);
    use_bed(session, &hand, "lies down before the bed goes", BED_FOOT);
    run(session, &["setblock 3 -60 0 air"]);
    step_ticks(session, 1);
    run(session, &[BY_THE_STRAW_BED]);
    use_bed(session, &hand, "lies down on straw", STRAW_FOOT);
    leave_bed(session, "leaves the straw bed");
    session.listen("gets up", WAKING);
    run(session, &["data get entity @s SleepTimer"]);
    run(session, VILLAGER_BED);
    use_bed(
        session,
        &hand,
        "uses a bed a villager sleeps in",
        VILLAGER_FOOT,
    );
    run(session, &["data get entity @e[type=villager,limit=1] Pos"]);
    use_bed(
        session,
        &hand,
        "uses the bed the villager left",
        VILLAGER_FOOT,
    );
    run(session, EMPTY_OCCUPIED_BED);
    use_bed(
        session,
        &hand,
        "uses an occupied bed nobody sleeps in",
        VILLAGER_FOOT,
    );
    run(session, VILLAGER_BED_GONE);
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "sleeping",
        &[(OPERATOR, sleeping)],
    )
}

fn hurt_asleep(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, HURT_SETUP);
    let hand = Sequence::default();
    for blow in BLOWS {
        run(session, &[BY_THE_BED, "time set 18000"]);
        use_bed(session, &hand, "lies down", BED_FOOT);
        session.step(blow, &[play::chat_command(blow)], WAKING);
        run(
            session,
            &["data get entity @s SleepTimer", "data get entity @s Pos"],
        );
    }
    run(session, HURT_DONE);
}

pub fn compare_hurt(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        HURT_GROUP,
        &[(OPERATOR, hurt_asleep)],
    )
}

fn blown_up_in_bed(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.attributes_last = true;
    run(session, BLAST_SETUP);
    session.step(
        "goes to the End's void",
        &[play::chat_command(TO_END)],
        ARRIVAL,
    );
    run(session, PLATFORM);
    let hand = Sequence::default();
    run(session, END_BED);
    session.step(
        "uses a bed in the End in creative",
        &[hand.click(MAIN_HAND, END_FOOT, Direction::Up, TOP)],
        BLAST,
    );
    run(session, BED_GONE);
    run(session, END_BED);
    run(session, &["gamemode survival"]);
    session.step(
        "uses a bed in the End in survival",
        &[hand.click(MAIN_HAND, END_FOOT, Direction::Up, TOP)],
        BLAST,
    );
    session.defer_teleports();
    session.step(
        "respawns after the blast",
        &[play::client_command(PERFORM_RESPAWN)],
        ARRIVAL,
    );
    session.confirm_teleport();
    session.step("has arrived", &[], BLAST);
    session.transcript.confirm_teleports = true;
    run(session, BLAST_DONE);
}

pub fn compare_blast(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        BLAST_GROUP,
        &[(OPERATOR, blown_up_in_bed)],
    )
}
