use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::interaction::{MAIN_HAND, Sequence};
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

pub const GROUP: &str = "sulfur-cubes";

const SETTLE: Duration = Duration::from_millis(1500);
const DISPENSING: Duration = Duration::from_millis(2500);
const DOWN: [f32; 2] = [0.0, 90.0];

const CUBES: &[&str] = &[
    r#"summon sulfur_cube ~3 ~ ~ {NoAI:1b,Size:1,UUID:[I;7,19,1,1],Tags:["plain"]}"#,
    r#"summon sulfur_cube ~-3 ~ ~ {NoAI:1b,Size:0,Age:-24000,UUID:[I;7,19,1,2],Tags:["baby"]}"#,
    r#"summon sulfur_cube ~ ~ ~3 {NoAI:1b,Silent:1b,Size:1,UUID:[I;7,19,1,3],Tags:["explosive"],equipment:{body:{id:"minecraft:tnt",count:1}}}"#,
    r#"summon sulfur_cube ~ ~ ~-3 {NoAI:1b,Size:1,UUID:[I;7,19,1,4],Tags:["muddy"],equipment:{body:{id:"minecraft:mud",count:1}}}"#,
    r#"summon sulfur_cube ~6 ~ ~6 {NoAI:1b,Silent:1b,Size:1,UUID:[I;7,19,1,5],Tags:["dud"],equipment:{body:{id:"minecraft:tnt",count:1}}}"#,
];
const SETTLED: &[&str] = &[
    "tick step 1",
    "data get entity @e[tag=explosive,limit=1] equipment",
    "attribute @e[tag=explosive,limit=1] minecraft:bounciness get",
    "attribute @e[tag=muddy,limit=1] minecraft:friction_modifier get",
    "data get entity @e[tag=plain,limit=1] Size",
    "data get entity @e[tag=baby,limit=1] Size",
    "data get entity @e[tag=baby,limit=1] Age",
];
const DIRT: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:dirt 2"];
const SWALLOWED: &[&str] = &[
    "tick step 1",
    "data get entity @e[tag=plain,limit=1] equipment",
    "attribute @e[tag=plain,limit=1] minecraft:knockback_resistance get",
    "attribute @e[tag=plain,limit=1] minecraft:air_drag_modifier get",
    "data get entity @e[tag=plain,limit=1] PersistenceRequired",
];
const STRUCK: &[&str] = &[
    "damage @e[tag=plain,limit=1] 1 minecraft:player_attack by @s",
    "data get entity @e[tag=plain,limit=1] Health",
    "data get entity @e[tag=plain,limit=1] Motion",
    "damage @e[tag=plain,limit=1] 1 minecraft:generic",
    "data get entity @e[tag=plain,limit=1] Health",
];
const CLAY: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:clay 2"];
const SWAPPED: &[&str] = &[
    "data get entity @e[tag=plain,limit=1] equipment",
    "attribute @e[tag=plain,limit=1] minecraft:knockback_resistance get",
    "execute if entity @e[type=item,nbt={Item:{id:\"minecraft:dirt\"}}]",
];
const SHEARS: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:shears"];
const SHORN: &[&str] = &[
    "data get entity @e[tag=muddy,limit=1] pickup_timer",
    "data get entity @e[tag=muddy,limit=1] equipment",
    "execute if entity @e[type=item,nbt={Item:{id:\"minecraft:mud\"}}]",
    "data get entity @s SelectedItem",
    "tick step 1",
];
const FLINT: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:flint_and_steel"];
const LIT: &[&str] = &[
    "data get entity @e[tag=explosive,limit=1] fuse",
    "data get entity @e[tag=explosive,limit=1] Invulnerable",
    "data get entity @s SelectedItem",
];
const DISABLED: &[&str] = &["gamerule tnt_explodes false"];
const ENABLED: &[&str] = &[
    "gamerule tnt_explodes true",
    "data get entity @e[tag=dud,limit=1] fuse",
];
const SLIME: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:slime_ball 2"];
const FED: &[&str] = &[
    "data get entity @e[tag=baby,limit=1] Age",
    "data get entity @e[tag=baby,limit=1] ForcedAge",
    "data get entity @s SelectedItem",
];
const DANDELION: &[&str] =
    &["item replace entity @s weapon.mainhand with minecraft:golden_dandelion"];
const LOCKED: &[&str] = &[
    "data get entity @e[tag=baby,limit=1] AgeLocked",
    "data get entity @e[tag=baby,limit=1] PersistenceRequired",
    "tick step 40",
];
const BUCKET: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:bucket"];
const BUCKETED: &[&str] = &[
    "execute unless entity @e[tag=plain]",
    "data get entity @s SelectedItem",
];
const RELEASED: &[&str] = &[
    "execute if entity @e[type=sulfur_cube,nbt={from_bucket:1b,NoAI:1b,Age:0}]",
    "data get entity @e[type=sulfur_cube,nbt={from_bucket:1b},limit=1] equipment",
    "data get entity @e[type=sulfur_cube,nbt={from_bucket:1b},limit=1] Size",
    "data get entity @s SelectedItem",
    "tick step 1",
];
const DISPENSER: &[&str] = &[
    "setblock ~8 ~ ~-6 minecraft:dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:tnt\",count:2}]}",
    r#"summon sulfur_cube ~9.5 ~ ~-5.5 {NoAI:1b,Silent:1b,Size:1,UUID:[I;7,19,1,6],Tags:["fed"]}"#,
    "setblock ~8 ~1 ~-6 minecraft:redstone_block",
    "tick step 5",
    "data get entity @e[tag=fed,limit=1] equipment",
    "data get block ~8 ~ ~-6 Items",
    "setblock ~8 ~1 ~-6 minecraft:air",
    "tick step 1",
    "item replace block ~8 ~ ~-6 container.0 with minecraft:shears",
    "setblock ~8 ~1 ~-6 minecraft:redstone_block",
    "tick step 5",
    "data get entity @e[tag=fed,limit=1] equipment",
    "data get entity @e[tag=fed,limit=1] pickup_timer",
    "data get block ~8 ~ ~-6 Items",
    "setblock ~8 ~1 ~-6 minecraft:air",
    "data merge entity @e[tag=fed,limit=1] {Size:0}",
    "kill @e[tag=fed]",
    "tick step 1",
];
const POURED: &[&str] = &[
    "item replace block ~8 ~ ~-6 container.0 with minecraft:sulfur_cube_bucket[minecraft:bucket_entity_data={NoAI:1b,Silent:1b,Health:8.0f,age:-24000,age_locked:1b}]",
    "setblock ~8 ~1 ~-6 minecraft:redstone_block",
    "tick step 5",
    "execute if entity @e[type=sulfur_cube,nbt={from_bucket:1b,Age:-24000,AgeLocked:1b,NoAI:1b}]",
    "data get block ~8 ~ ~-6 Items",
];
const CLEANUP: &[&str] = &[
    "gamerule send_command_feedback false",
    "gamerule log_admin_commands false",
    "item replace entity @e[tag=explosive] armor.body with minecraft:air",
    "tick step 1",
    "item replace entity @e[tag=dud] armor.body with minecraft:air",
    "tick step 1",
    "item replace entity @e[type=sulfur_cube,nbt={from_bucket:1b,Age:0}] armor.body with minecraft:air",
    "tick step 1",
    "execute as @e[type=sulfur_cube] run data merge entity @s {Size:0}",
    "gamerule log_admin_commands true",
    "gamerule send_command_feedback true",
    "kill @e[type=sulfur_cube]",
    "kill @e[type=item]",
    "setblock ~8 ~1 ~-6 minecraft:air",
    "setblock ~8 ~ ~-6 minecraft:air",
];
const HOT: &[&str] = &[
    r#"summon sulfur_cube ~ ~ ~-16 {NoAI:1b,Silent:1b,Size:1,UUID:[I;7,19,1,7],Tags:["hot"],equipment:{body:{id:"minecraft:magma_block",count:1}}}"#,
    "tick step 1",
    "attribute @e[tag=hot,limit=1] minecraft:knockback_resistance get",
    r#"summon pig ~ ~ ~-12 {NoAI:1b,Silent:1b,UUID:[I;7,19,1,8],DeathLootTable:"minecraft:empty",Tags:["warmed"]}"#,
    "tick step 1",
    "tp @e[tag=hot] ~ ~ ~-12",
    "tick step 1",
    "data get entity @e[tag=warmed,limit=1] Health",
    "data get entity @e[tag=warmed,limit=1] Motion",
    "data get entity @e[tag=hot,limit=1] Motion",
    r#"summon minecart ~4 ~ ~-12 {UUID:[I;7,19,1,10],Tags:["carted"]}"#,
    "tp @e[tag=hot] ~4 ~ ~-12",
    "tick step 1",
    "data get entity @e[tag=carted,limit=1] Motion",
    "kill @e[tag=carted]",
    "item replace entity @e[tag=hot] armor.body with minecraft:air",
    "tick step 1",
    "data merge entity @e[tag=hot,limit=1] {Size:0}",
    "kill @e[tag=hot]",
    "kill @e[tag=warmed]",
    r#"summon sulfur_cube ~4 ~ ~-16 {NoAI:1b,Silent:1b,Size:0,Age:-24000,UUID:[I;7,19,1,9],Tags:["grown"]}"#,
    "tick step 1",
    "data merge entity @e[tag=grown,limit=1] {Age:0}",
    "data get entity @e[tag=grown,limit=1] Size",
    "data get entity @e[tag=grown,limit=1] Health",
    "tick step 1",
    "data merge entity @e[tag=grown,limit=1] {Size:0}",
    "kill @e[tag=grown]",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, pen)
}

fn pen(party: &mut Party<'_>) {
    alone(party);
    party.session(OPERATOR).transcript.attributes_last = true;
    freeze(party);
    let cubes = commands(party, CUBES, SETTLE);
    let [plain, baby, explosive, muddy, dud] = cubes[..] else {
        panic!("five sulfur cubes were summoned");
    };
    commands(party, SETTLED, SETTLE);
    commands(party, DIRT, SETTLE);
    party.step_for(
        OPERATOR,
        "feeds dirt to the plain cube",
        &[use_on(plain)],
        SETTLE,
    );
    commands(party, SWALLOWED, SETTLE);
    commands(party, STRUCK, SETTLE);
    commands(party, CLAY, SETTLE);
    party.step_for(
        OPERATOR,
        "swaps the dirt for clay",
        &[use_on(plain)],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "offers the same clay again",
        &[use_on(plain)],
        SETTLE,
    );
    commands(party, SWAPPED, SETTLE);
    commands(party, SHEARS, SETTLE);
    party.step_for(OPERATOR, "shears the muddy cube", &[use_on(muddy)], SETTLE);
    commands(party, SHORN, SETTLE);
    commands(party, FLINT, SETTLE);
    party.step_for(
        OPERATOR,
        "lights the explosive cube",
        &[use_on(explosive)],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "taps the primed cube",
        &[use_on(explosive)],
        SETTLE,
    );
    commands(party, LIT, SETTLE);
    commands(party, DISABLED, SETTLE);
    party.step_for(
        OPERATOR,
        "lights the dud with tnt off",
        &[use_on(dud)],
        SETTLE,
    );
    commands(party, ENABLED, SETTLE);
    commands(party, SLIME, SETTLE);
    party.step_for(OPERATOR, "feeds the baby", &[use_on(baby)], SETTLE);
    party.step_for(
        OPERATOR,
        "offers slime to an adult",
        &[use_on(muddy)],
        SETTLE,
    );
    commands(party, FED, SETTLE);
    commands(party, DANDELION, SETTLE);
    party.step_for(OPERATOR, "locks the baby's age", &[use_on(baby)], SETTLE);
    commands(party, LOCKED, SETTLE);
    commands(party, BUCKET, SETTLE);
    party.step_for(OPERATOR, "buckets the clay cube", &[use_on(plain)], SETTLE);
    commands(party, BUCKETED, SETTLE);
    let operator = Sequence::default();
    party.step_for(
        OPERATOR,
        "pours the bucket out",
        &[operator.use_item(MAIN_HAND, DOWN)],
        SETTLE,
    );
    commands(party, RELEASED, SETTLE);
    commands(party, DISPENSER, DISPENSING);
    commands(party, POURED, DISPENSING);
    commands(party, CLEANUP, SETTLE);
    commands(party, HOT, SETTLE);
}
