use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_data::entity_data_ids::{
    CHICKEN_DATA_SOUND_VARIANT_ID, COW_DATA_SOUND_VARIANT_ID, MOB_DATA_MOB_FLAGS_ID,
    PIG_DATA_SOUND_VARIANT_ID,
};
use calcite_data::packets::play::clientbound as play_out;
use calcite_protocol::Reader;
use calcite_protocol::play::{self, UseItemRequest};

use super::combat::{PARTICLES_SERIALIZER, particle_list};
use super::commands::run;
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::normalize::hex;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

pub const GROUP: &str = "spawn-eggs";
const POWER: &str = "redstone_block";
const TOP: [f32; 3] = [0.5, 1.0, 0.5];
const WATER_PITCH: f32 = 30.0;
const POSITIONS: &str = r#"tellraw @s {"nbt":"Pos","entity":"@e[type=!player]"}"#;
const NAME: &str = r#"tellraw @s {"nbt":"CustomName","entity":"@e[type=pig,name=Wilbur]"}"#;
const DETAILS: &[&str] = &[
    r#"tellraw @s {"nbt":"data","entity":"@e[type=sheep]"}"#,
    r#"tellraw @s {"nbt":"Health","entity":"@e[tag=hatched]"}"#,
    r#"tellraw @s {"nbt":"variant","entity":"@e[type=pig]"}"#,
    r#"tellraw @s {"nbt":"VillagerData","entity":"@e[type=villager]"}"#,
];
const DISPENSING: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "setblock -3 -60 -3 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:cow_spawn_egg\",count:2,components:{\"minecraft:entity_data\":{id:\"minecraft:cow\",NoAI:1b,Silent:1b}}}]}",
    "setblock -3 -60 -4 redstone_block",
    r#"tellraw @s {"nbt":"Pos","entity":"@e[type=cow,x=-2,y=-60,z=-3,distance=..1]"}"#,
    "data get block -3 -60 -3 Items",
    "kill @e[type=cow]",
    "setblock -3 -60 -7 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:pig_spawn_egg\",count:1,components:{\"minecraft:entity_data\":{id:\"minecraft:armor_stand\",NoGravity:1b}}}]}",
    "setblock -3 -60 -8 redstone_block",
    r#"tellraw @s {"nbt":"Pos","entity":"@e[type=armor_stand]"}"#,
    "data get block -3 -60 -7 Items",
    "kill @e[type=armor_stand]",
    "setblock -3 -60 -13 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:pig_spawn_egg\",count:1,components:{\"minecraft:entity_data\":{id:\"minecraft:area_effect_cloud\",Duration:2000,Radius:0.5f},\"minecraft:potion_contents\":{potion:\"minecraft:poison\"},\"minecraft:potion_duration_scale\":0.5f}}]}",
    "setblock -3 -60 -14 redstone_block",
    "data get entity @e[type=area_effect_cloud,limit=1] potion_contents",
    "data get entity @e[type=area_effect_cloud,limit=1] potion_duration_scale",
    "kill @e[type=area_effect_cloud]",
    "setblock -3 -60 -16 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:pig_spawn_egg\",count:1,components:{\"minecraft:entity_data\":{id:\"minecraft:snowball\",NoGravity:1b,Rotation:[90.0f,0.0f]},\"minecraft:can_break\":{blocks:\"minecraft:stone\"}}}]}",
    "setblock -3 -60 -17 redstone_block",
    "data get entity @e[type=snowball,limit=1] can_break",
    "kill @e[type=snowball]",
    r#"setblock -3 -60 -10 trial_spawner{normal_config:{spawn_potentials:[{data:{entity:{Tags:["kept"]},custom_spawn_rules:{block_light_limit:3},extra:1b},weight:1},{data:{entity:5},weight:1},{data:{},weight:1},{weight:2},{data:{entity:{}},weight:-1},7]}}"#,
    "data get block -3 -60 -10 normal_config",
    "setblock -3 -60 -10 air",
];

fn hatches(entry: &str) -> bool {
    entry.starts_with(&hex(&[play_out::ADD_ENTITY as u8]))
}

fn dispensing(session: &mut Session) {
    session.transcript.mask_hatched = true;
    session.transcript.confirm_teleports = true;
    for command in DISPENSING {
        match command.ends_with(POWER) {
            true => session.awaiting(
                &format!("/{command}"),
                &[play::chat_command(command)],
                hatches,
                STEP,
            ),
            false => run(session, &[command]),
        }
    }
    run(session, SPAWNER);
    let hand = Sequence::default();
    session.step(
        "sets the spawner to pigs",
        &[hand.click(MAIN_HAND, [4, -61, 4], Direction::Up, TOP)],
        STEP,
    );
    run(
        session,
        &[
            "data get block 4 -61 4 SpawnData",
            "gamerule spawner_blocks_work false",
        ],
    );
    session.step(
        "can't set a disabled spawner",
        &[hand.click(MAIN_HAND, [4, -61, 4], Direction::Up, TOP)],
        STEP,
    );
    run(
        session,
        &[
            "gamerule spawner_blocks_work true",
            "setblock 4 -61 4 grass_block",
        ],
    );
    session.step("waits for the cow to vanish", &[], VANISH);
}

const SPAWNER: &[&str] = &[
    "tp @s 4.5 -60 2.5 0 60",
    "setblock 4 -61 4 spawner{Delay:32000,RequiredPlayerRange:0}",
    "item replace entity @s hotbar.0 with pig_spawn_egg 2",
    "item replace entity @s hotbar.1 with air",
];
const TRIAL: [i32; 3] = [4, -61, 4];
const TRIAL_DATA: &str = "data get block 4 -61 4";
const TRIAL_SETUP: &[&str] = &[
    "tick freeze",
    "tp @s 4.5 -60 2.5 0 60",
    "setblock 4 -61 4 trial_spawner",
    "item replace entity @s hotbar.0 with pig_spawn_egg 4",
];
const TRIAL_ACTIVE: &[&str] = &[
    "setblock 4 -61 4 air",
    "setblock 4 -61 4 trial_spawner[trial_spawner_state=active]{normal_config:{spawn_range:7,total_mobs:6.0f,ticks_between_spawn:20,junk:1b},ominous_config:{loot_tables_to_eject:[{data:\"spawners/trial_chamber/key\",weight:2}]},target_cooldown_length:100,total_mobs_spawned:3,next_mob_spawns_at:9L,cooldown_ends_at:50L,registered_players:[[I;1,2,3,4]]}",
    "data get block 4 -61 4",
];
const TRIAL_ENTITY_DATA: &[&str] = &[
    "setblock 4 -61 4 air",
    "setblock 4 -61 4 trial_spawner{required_player_range:20,ominous_config:{spawn_range:9}}",
    "item replace entity @s hotbar.0 with cow_spawn_egg[entity_data={id:\"minecraft:cow\",Health:5.0f}]",
];

const TRIAL_REFERENCED: &[&str] = &[
    TRIAL_DATA,
    "item replace entity @s hotbar.0 with pig_spawn_egg",
    "setblock 4 -61 4 air",
    "setblock 4 -61 4 trial_spawner{normal_config:\"minecraft:trial_chamber/breeze/normal\",ominous_config:\"trial_chamber/breeze/ominous\"}",
    TRIAL_DATA,
];

fn trial_spawners(session: &mut Session) {
    let hand = Sequence::default();
    run(session, TRIAL_SETUP);
    session.step(
        "sets the trial spawner to pigs",
        &[hand.click(MAIN_HAND, TRIAL, Direction::Up, TOP)],
        STEP,
    );
    run(session, &[TRIAL_DATA]);
    run(session, TRIAL_ACTIVE);
    session.step(
        "resets an active trial spawner",
        &[hand.click(MAIN_HAND, TRIAL, Direction::Up, TOP)],
        STEP,
    );
    run(session, &[TRIAL_DATA]);
    run(session, TRIAL_ENTITY_DATA);
    session.step(
        "sets entity data on a trial spawner",
        &[hand.click(MAIN_HAND, TRIAL, Direction::Up, TOP)],
        STEP,
    );
    run(session, TRIAL_REFERENCED);
    session.step(
        "overrides a trial chamber config",
        &[hand.click(MAIN_HAND, TRIAL, Direction::Up, TOP)],
        STEP,
    );
    run(
        session,
        &[TRIAL_DATA, "setblock 4 -61 4 air", "tick unfreeze"],
    );
}

const VANISH: std::time::Duration = std::time::Duration::from_millis(1500);
const STONE: [i32; 3] = [2, -61, 0];
const GRASS: [i32; 3] = [2, -60, 2];
const SLAB: [i32; 3] = [-2, -61, 0];

const SETUP: &[&str] = &[
    "tick freeze",
    "gamerule mob_drops false",
    "tp @s 0.5 -60 0.5 -90 0",
    "setblock 2 -61 0 stone",
    "setblock 2 -60 2 short_grass",
    "setblock -2 -61 0 stone_slab",
    "setblock 0 -61 3 water",
    "clear",
    "item replace entity @s hotbar.0 with pig_spawn_egg 5",
    "item replace entity @s hotbar.1 with cow_spawn_egg",
    "item replace entity @s hotbar.4 with pig_spawn_egg[custom_name=\"Wilbur\"]",
    "item replace entity @s hotbar.2 with pig_spawn_egg[pig/variant=\"minecraft:cold\"]",
    "item replace entity @s hotbar.3 with sheep_spawn_egg[sheep/color=\"lime\",custom_data={hatched:1b}]",
    "item replace entity @s hotbar.5 with cow_spawn_egg[entity_data={id:\"minecraft:cow\",Health:3.0f,Glowing:1b,Tags:[\"hatched\"]}]",
    "item replace entity @s hotbar.7 with villager_spawn_egg[villager/variant=\"minecraft:desert\"]",
    "scoreboard objectives add hatched minecraft.used:minecraft.pig_spawn_egg",
    "scoreboard objectives setdisplay sidebar hatched",
];

fn select(session: &mut Session, slot: i16) {
    session.step(
        &format!("select slot {slot}"),
        &[play::set_carried_item(slot)],
        STEP,
    );
}

fn hatching(session: &mut Session) {
    let hand = Sequence::default();
    session.transcript.confirm_teleports = true;
    session.transcript.mask_hatched = true;
    run(session, SETUP);
    session.step(
        "pig on stone",
        &[hand.click(MAIN_HAND, STONE, Direction::Up, TOP)],
        STEP,
    );
    session.step(
        "pig into the grass",
        &[hand.click(MAIN_HAND, GRASS, Direction::Up, TOP)],
        STEP,
    );
    session.step(
        "pig against the stone's side",
        &[hand.click(MAIN_HAND, STONE, Direction::West, [0.0, 0.5, 0.5])],
        STEP,
    );
    session.step(
        "pig on a slab",
        &[hand.click(MAIN_HAND, SLAB, Direction::Up, [0.5, 0.5, 0.5])],
        STEP,
    );
    let into_water = play::use_item(&UseItemRequest {
        hand: 0,
        sequence: hand.next(),
        yaw: 0.0,
        pitch: WATER_PITCH,
    });
    session.step("pig into water", &[into_water], STEP);
    select(session, 1);
    session.step(
        "cow on stone",
        &[hand.click(MAIN_HAND, STONE, Direction::Up, TOP)],
        STEP,
    );
    let cow = calcite_data::entity_type_id("minecraft:cow").expect("vanilla has cows") as i32;
    let parent = session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, kind)| *kind == cow)
        .map(|(id, _)| *id)
        .expect("the cow hatched");
    run(
        session,
        &["item replace entity @s hotbar.6 with cow_spawn_egg 2"],
    );
    select(session, 6);
    let calf = play::interact(&play::InteractRequest {
        entity: parent,
        hand: 0,
        location: [0.0, 0.5, 0.0],
        secondary: false,
    });
    session.step("hatches a calf from the cow", &[calf], STEP);
    select(session, 4);
    session.step(
        "named pig",
        &[hand.click(MAIN_HAND, STONE, Direction::Up, TOP)],
        STEP,
    );
    select(session, 2);
    session.step(
        "cold pig",
        &[hand.click(MAIN_HAND, STONE, Direction::Up, TOP)],
        STEP,
    );
    select(session, 3);
    session.step(
        "lime sheep",
        &[hand.click(MAIN_HAND, STONE, Direction::Up, TOP)],
        STEP,
    );
    select(session, 5);
    session.step(
        "cow with entity data",
        &[hand.click(MAIN_HAND, STONE, Direction::Up, TOP)],
        STEP,
    );
    select(session, 7);
    session.step(
        "desert villager",
        &[hand.click(MAIN_HAND, STONE, Direction::Up, TOP)],
        STEP,
    );
    variants(session, &hand);
    run(session, DETAILS);
    run(
        session,
        &[
            POSITIONS,
            NAME,
            "kill @e[type=cow,nbt={Age:-24000}]",
            "gamerule send_command_feedback false",
            "execute as @e[type=!player] run data merge entity @s {Silent:1b}",
            "gamerule send_command_feedback true",
            "kill @e[type=!player,type=!mannequin]",
        ],
    );
}

const VARIANT_EGGS: &[(&str, &str)] = &[
    (
        "snowy wolf with a blue collar",
        r#"item replace entity @s hotbar.7 with wolf_spawn_egg[wolf/variant="minecraft:snowy",wolf/sound_variant="minecraft:cute",wolf/collar="blue",entity_data={id:"minecraft:wolf",NoAI:1b,Silent:1b}]"#,
    ),
    (
        "calico cat with a lime collar",
        r#"item replace entity @s hotbar.7 with cat_spawn_egg[cat/variant="minecraft:calico",cat/sound_variant="minecraft:royal",cat/collar="lime",entity_data={id:"minecraft:cat",NoAI:1b,Silent:1b}]"#,
    ),
    (
        "green parrot",
        r#"item replace entity @s hotbar.7 with parrot_spawn_egg[parrot/variant="green",entity_data={id:"minecraft:parrot",NoAI:1b,Silent:1b}]"#,
    ),
    (
        "mannequin with a profile",
        r#"item replace entity @s hotbar.7 with pig_spawn_egg[profile={id:[I;1,2,3,4],name:"Bob"},entity_data={id:"minecraft:mannequin"}]"#,
    ),
];
const VARIANT_CHECKS: &[&str] = &[
    r#"tellraw @s {"nbt":"variant","entity":"@e[type=wolf]"}"#,
    r#"tellraw @s {"nbt":"sound_variant","entity":"@e[type=wolf]"}"#,
    r#"tellraw @s {"nbt":"CollarColor","entity":"@e[type=wolf]"}"#,
    r#"tellraw @s {"nbt":"variant","entity":"@e[type=cat]"}"#,
    r#"tellraw @s {"nbt":"sound_variant","entity":"@e[type=cat]"}"#,
    r#"tellraw @s {"nbt":"CollarColor","entity":"@e[type=cat]"}"#,
    r#"tellraw @s {"nbt":"Variant","entity":"@e[type=parrot]"}"#,
    r#"tellraw @s {"nbt":"profile","entity":"@e[type=mannequin]"}"#,
    "data merge entity @e[type=mannequin,limit=1] {Rotation:[0.0f,0.0f]}",
];
const VARIANT_SLOT: i16 = 7;

fn variants(session: &mut Session, hand: &Sequence) {
    select(session, VARIANT_SLOT);
    for (label, egg) in VARIANT_EGGS {
        run(session, &[egg]);
        session.step(
            label,
            &[hand.click(MAIN_HAND, STONE, Direction::Up, TOP)],
            STEP,
        );
    }
    run(session, VARIANT_CHECKS);
}

const PARENT_AT: &str = "2.5 -60 0.5";
const PARENTS: &[(&str, &str, &str)] = &[
    (
        "villager",
        r#"{NoAI:1b,Silent:1b,VillagerData:{type:"minecraft:plains",profession:"minecraft:none",level:1}}"#,
        "villager_spawn_egg",
    ),
    (
        "zombie",
        "{NoAI:1b,Silent:1b,IsBaby:0b}",
        "zombie_spawn_egg",
    ),
    ("husk", "{NoAI:1b,Silent:1b,IsBaby:0b}", "husk_spawn_egg"),
    ("squid", "{NoAI:1b,Silent:1b}", "squid_spawn_egg"),
    ("dolphin", "{NoAI:1b,Silent:1b}", "dolphin_spawn_egg"),
    (
        "piglin",
        "{NoAI:1b,Silent:1b,IsImmuneToZombification:1b,IsBaby:0b}",
        "piglin_spawn_egg",
    ),
    (
        "zoglin",
        "{NoAI:1b,Silent:1b,IsBaby:0b}",
        "zoglin_spawn_egg",
    ),
    (
        "sulfur_cube",
        "{NoAI:1b,Silent:1b,Size:0}",
        "sulfur_cube_spawn_egg",
    ),
    (
        "wandering_trader",
        "{NoAI:1b,Silent:1b}",
        "wandering_trader_spawn_egg",
    ),
    (
        "piglin_brute",
        "{NoAI:1b,Silent:1b,IsImmuneToZombification:1b}",
        "piglin_brute_spawn_egg",
    ),
];
const BABY_CHECKS: &[&str] = &[
    r#"tellraw @s {"nbt":"Age","entity":"@e[type=!player]"}"#,
    r#"tellraw @s {"nbt":"IsBaby","entity":"@e[type=!player]"}"#,
    r#"tellraw @s {"nbt":"VillagerData","entity":"@e[type=villager]"}"#,
    r#"tellraw @s {"nbt":"Size","entity":"@e[type=sulfur_cube]"}"#,
    r#"tellraw @s {"nbt":"Health","entity":"@e[type=!player]"}"#,
];

fn babies(session: &mut Session) {
    session.transcript.mask_hatched = true;
    session.transcript.mask_equipment = true;
    run(
        session,
        &[
            "tick freeze",
            "gamerule mob_drops false",
            "tp @s 0.5 -60 0.5 -90 0",
            "clear",
        ],
    );
    select(session, 0);
    for (name, data, egg) in PARENTS {
        run(
            session,
            &[
                &format!("summon {name} {PARENT_AT} {data}"),
                &format!("item replace entity @s hotbar.0 with {egg} 2"),
            ],
        );
        let kind = calcite_data::entity_type_id(&format!("minecraft:{name}"))
            .expect("vanilla has the parent") as i32;
        let parent = session
            .transcript
            .spawned
            .iter()
            .rev()
            .find(|(_, spawned)| *spawned == kind)
            .map(|(id, _)| *id)
            .expect("the parent was summoned");
        let used = play::interact(&play::InteractRequest {
            entity: parent,
            hand: 0,
            location: [0.0, 0.5, 0.0],
            secondary: false,
        });
        session.step(&format!("egg on a {name}"), &[used], STEP);
    }
    run(session, BABY_CHECKS);
    run(
        session,
        &[
            "execute in minecraft:the_nether run tp @e[type=!player] 0.5 128 0.5",
            "clear",
            "tick unfreeze",
        ],
    );
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[
            (OPERATOR, babies),
            (OPERATOR, dispensing),
            (OPERATOR, trial_spawners),
            (OPERATOR, hatching),
        ],
    )
}

const DATA_END: u8 = 0xff;
const BYTE: i32 = 0;
const INT: i32 = 1;
const FLOAT: i32 = 3;
const BOOLEAN: i32 = 8;
const VILLAGER: i32 = calcite_data::data_serializers::VILLAGER_DATA as i32;
const OPTIONAL_BLOCK_POS: i32 = calcite_data::data_serializers::OPTIONAL_BLOCK_POS as i32;
const LEFT_HANDED: u8 = 2;
const UNFLAGGED: &str = "00";
const SOUND_VARIANTS: [u8; 3] = [
    PIG_DATA_SOUND_VARIANT_ID,
    COW_DATA_SOUND_VARIANT_ID,
    CHICKEN_DATA_SOUND_VARIANT_ID,
];

fn optional_block_pos(reader: &mut Reader) -> Option<String> {
    if !reader.bool().ok()? {
        return Some("none".to_owned());
    }
    reader.i64().ok().map(|packed| format!("{packed:016x}"))
}

fn villager_data(reader: &mut Reader) -> Option<String> {
    let [kind, profession, level] = [
        reader.varint().ok()?,
        reader.varint().ok()?,
        reader.varint().ok()?,
    ];
    Some(format!("{kind}/{profession}/{level}"))
}

pub fn masked_hatched_data(rest: &[u8]) -> String {
    let mut reader = Reader::new(rest);
    let mut entries = Vec::new();
    loop {
        let Ok(index) = reader.u8() else {
            return hex(rest);
        };
        if index == DATA_END {
            return entries.join(" ");
        }
        let value = match reader.varint() {
            Ok(BYTE | BOOLEAN) => reader
                .u8()
                .ok()
                .map(|value| {
                    if index == MOB_DATA_MOB_FLAGS_ID {
                        value & !LEFT_HANDED
                    } else {
                        value
                    }
                })
                .map(|value| format!("{value:02x}")),
            Ok(FLOAT) => reader.f32().ok().map(|value| format!("{value}")),
            Ok(VILLAGER) => villager_data(&mut reader),
            Ok(OPTIONAL_BLOCK_POS) => optional_block_pos(&mut reader),
            Ok(PARTICLES_SERIALIZER) => particle_list(&mut reader),
            Ok(INT) | Ok(_) => reader.varint().ok().map(|value| format!("{value}")),
            Err(_) => None,
        };
        let Some(value) = value else {
            return hex(rest);
        };
        if SOUND_VARIANTS.contains(&index) || index == MOB_DATA_MOB_FLAGS_ID && value == UNFLAGGED {
            continue;
        }
        entries.push(format!("{index}={value}"));
    }
}
