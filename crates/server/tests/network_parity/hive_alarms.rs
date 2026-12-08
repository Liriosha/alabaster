use std::net::SocketAddr;

use calcite_data::Direction;

use super::commands::{run, step_ticks_at_once};
use super::interaction::{Sequence, select, turn};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::waits::STEP;

pub const GROUP: &str = "hive-alarms";

const SIDE: f32 = 0.5;
const FACING: [f32; 2] = [-90.0, 0.0];
const SHEARS: i16 = 0;
const BOTTLE: i16 = 1;
const AXE: i16 = 2;
const SILK_AXE: i16 = 3;
const FIRE_BEE_TICKS: u64 = 10;
const SETTLE_TICKS: u64 = 35;
const HARVESTED: [i32; 3] = [22, -60, -2];
const SMOKED: [i32; 3] = [22, -60, 0];
const EVICTED: [i32; 3] = [22, -60, 2];
const CALMED: [i32; 3] = [22, -59, 0];
const KEPT: [i32; 3] = [22, -59, 2];

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "difficulty easy",
    "gamemode survival",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "item replace entity @s hotbar.0 with minecraft:shears",
    "item replace entity @s hotbar.1 with minecraft:glass_bottle",
    "item replace entity @s hotbar.2 with minecraft:netherite_axe[enchantments={\"minecraft:efficiency\":5}]",
    "item replace entity @s hotbar.3 with minecraft:netherite_axe[enchantments={\"minecraft:silk_touch\":1}]",
    "effect give @s minecraft:haste infinite 20 true",
];

const BEE: &str =
    "{entity_data:{id:\"minecraft:bee\",NoAI:1b,Silent:1b},ticks_in_hive:0,min_ticks_in_hive:2400}";

fn hive(pos: [i32; 3], honey: i32, bees: usize) -> String {
    let [x, y, z] = pos;
    let bees = vec![BEE; bees].join(",");
    format!(
        "setblock {x} {y} {z} minecraft:beehive[facing=west,honey_level={honey}]{{bees:[{bees}]}}"
    )
}

const SHORN: [i32; 3] = [41, -60, -6];
const BLOCKED: [i32; 3] = [43, -60, -6];
const BURNT: [i32; 3] = [22, -60, -4];
const FAR_BLOCKS: &[&str] = &[
    "setblock 42 -60 -6 minecraft:stone",
    "setblock 41 -60 -5 minecraft:dispenser[facing=north]{Items:[{Slot:0b,id:\"minecraft:shears\",count:1}]}",
    "setblock 43 -60 -5 minecraft:dispenser[facing=north]{Items:[{Slot:0b,id:\"minecraft:glass_bottle\",count:1}]}",
];
const CAMPFIRE: &str = "setblock 22 -61 0 minecraft:campfire";

const HARVEST_CHECKS: &[&str] = &[
    "data get block 22 -60 -2 bees",
    "execute if block 22 -60 -2 minecraft:beehive[honey_level=0]",
];
const SMOKED_CHECKS: &[&str] = &[
    "data get block 22 -60 0 bees",
    "execute if block 22 -60 0 minecraft:beehive[honey_level=0]",
];
const EVICTED_CHECKS: &[&str] = &[
    "execute if block 22 -60 2 minecraft:air",
    "execute if entity @e[type=bee,nbt={CannotEnterHiveTicks:400}]",
];
const CALMED_CHECKS: &[&str] = &[
    "execute if block 22 -59 0 minecraft:air",
    "execute if entity @e[type=bee,nbt={CannotEnterHiveTicks:400}]",
];
const KEPT_CHECKS: &[&str] = &[
    "execute if block 22 -59 2 minecraft:air",
    "data get entity @e[type=item,nbt={Item:{id:\"minecraft:beehive\"}},limit=1,sort=nearest] Item.components",
];
const FIRE: &[&str] = &[
    "setblock 22 -60 -5 minecraft:fire",
    "data get block 22 -60 -4 bees",
    "setblock 22 -60 -5 minecraft:air",
];
const POWER: &[&str] = &[
    "setblock 41 -59 -5 minecraft:redstone_block",
    "setblock 43 -59 -5 minecraft:redstone_block",
];
const DISPENSED_CHECKS: &[&str] = &[
    "data get block 41 -60 -6 bees",
    "execute if block 41 -60 -6 minecraft:beehive[honey_level=0]",
    "data get block 43 -60 -6 bees",
    "execute if block 43 -60 -6 minecraft:beehive[honey_level=0]",
    "data get block 43 -60 -5 Items",
    "execute if entity @e[type=bee]",
    "kill @e[type=item]",
];
const CLEAN_UP: &[&str] = &["kill @e[type=bee]", "kill @e[type=item]"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, alarm)])
}

fn use_on(session: &mut Session, operator: &Sequence, slot: i16, label: &str, pos: [i32; 3]) {
    session.step(
        label,
        &[
            select(slot),
            operator.place_beside(pos, Direction::West, SIDE),
        ],
        STEP,
    );
}

fn chop(session: &mut Session, operator: &Sequence, slot: i16, label: &str, pos: [i32; 3]) {
    session.step(label, &[select(slot), operator.start(pos)], STEP);
}

fn alarm(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let operator = Sequence::default();
    run(session, SETUP);
    session.step("stands on the ground", &turn(FACING, true), STEP);
    run(
        session,
        &[
            &hive(SHORN, 5, 1),
            FAR_BLOCKS[0],
            &hive(BLOCKED, 5, 1),
            FAR_BLOCKS[1],
            FAR_BLOCKS[2],
            &hive(BURNT, 0, 1),
        ],
    );
    run(session, FIRE);
    step_ticks_at_once(session, FIRE_BEE_TICKS);
    run(session, POWER);
    step_ticks_at_once(session, SETTLE_TICKS);
    run(session, DISPENSED_CHECKS);
    run(
        session,
        &[
            &hive(HARVESTED, 5, 2),
            CAMPFIRE,
            &hive(SMOKED, 5, 1),
            &hive(EVICTED, 0, 2),
            &hive(CALMED, 0, 1),
            &hive(KEPT, 3, 1),
        ],
    );
    use_on(
        session,
        &operator,
        SHEARS,
        "shears a hive with no smoke",
        HARVESTED,
    );
    run(session, HARVEST_CHECKS);
    use_on(session, &operator, BOTTLE, "bottles a smoked hive", SMOKED);
    run(session, SMOKED_CHECKS);
    chop(session, &operator, AXE, "chops a hive with bees", EVICTED);
    run(session, EVICTED_CHECKS);
    chop(
        session,
        &operator,
        AXE,
        "chops a smoked hive with a bee",
        CALMED,
    );
    run(session, CALMED_CHECKS);
    chop(
        session,
        &operator,
        SILK_AXE,
        "chops a hive with silk touch",
        KEPT,
    );
    run(session, KEPT_CHECKS);
    run(session, CLEAN_UP);
}
