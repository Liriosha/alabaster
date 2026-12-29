use std::net::SocketAddr;

use calcite_protocol::play::{self, StructureBlockEdit};

use super::commands::{run, step_ticks_on_sync};
use super::join::Session;
use super::placement::SETUP;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const UPDATE_DATA: i32 = 0;
const SAVE_AREA: i32 = 1;
const LOAD_AREA: i32 = 2;
const SCAN_AREA: i32 = 3;
const SAVE: i32 = 0;
const LOAD: i32 = 1;
const CORNER: i32 = 2;
const BUILD: &[&str] = &[
    "tick freeze",
    "fill 2 -60 2 4 -58 4 stone",
    "setblock 3 -59 3 air",
    "setblock 3 -60 3 oak_stairs[facing=east]",
    r#"setblock 2 -59 3 chest[facing=east]{Items:[{Slot:3b,id:"minecraft:apple",count:5}]}"#,
    "setblock 4 -58 4 structure_void",
    "setblock 3 -58 3 lantern",
    r#"summon armor_stand 3.5 -59 3.5 {NoGravity:1b,UUID:[I;9,9,9,9],Rotation:[30.0f,0.0f]}"#,
    "setblock 0 -60 0 structure_block[mode=save]",
    "setblock 10 -60 0 structure_block[mode=load]",
    "setblock 20 -60 0 structure_block[mode=load]",
];
const CHECK_SAVE: &[&str] = &[
    "data get block 0 -60 0 name",
    "data get block 0 -60 0 sizeX",
    "data get block 10 -60 0 sizeY",
    "data get block 10 -60 0 author",
];
const PLACED: &[&str] = &[
    "execute if block 12 -60 2 stone",
    "execute if block 13 -60 3 oak_stairs[facing=south]",
    "data get block 12 -59 3 Items",
    "execute if entity @e[type=armor_stand,x=10,y=-61,z=0,dx=8,dy=4,dz=8]",
];
const DECAYED: &[&str] = &[
    "execute if block 22 -60 2 stone",
    "execute if block 23 -60 2 stone",
    "execute if block 24 -60 2 stone",
    "execute if block 22 -59 4 stone",
    "execute if block 24 -58 2 stone",
    "execute if block 23 -58 3 lantern",
];
const SCAN: &[&str] = &[
    r#"setblock 30 -61 0 structure_block[mode=corner]{name:"sharp:scan",mode:"CORNER"}"#,
    r#"setblock 34 -57 5 structure_block[mode=corner]{name:"sharp:scan",mode:"CORNER"}"#,
    "setblock 32 -61 2 structure_block[mode=save]",
];
const TRIGGER: &[&str] = &[
    r#"setblock 40 -60 0 structure_block[mode=load]{name:"sharp:test",posX:2,posY:0,posZ:2,sizeX:3,sizeY:3,sizeZ:3,ignoreEntities:1b}"#,
    "setblock 40 -60 -1 redstone_block",
    "execute if block 42 -60 2 stone",
    "setblock 50 -60 0 structure_block[mode=save]",
];
const INSIDE: &[&str] = &[
    r#"setblock 60 -60 0 structure_block[mode=save]{mode:"SAVE",name:"sharp:inside",posX:2,posY:0,posZ:2,sizeX:1,sizeY:2,sizeZ:1,ignoreEntities:0b}"#,
    "setblock 60 -60 1 repeater[facing=south,delay=2]",
    r#"setblock 61 -60 2 dispenser[facing=east]{Items:[{Slot:0b,id:"minecraft:armor_stand",count:1}]}"#,
    "setblock 60 -60 2 redstone_block",
];
const INSIDE_TICKS: u64 = 6;
const INSIDE_CHECKS: &[&str] = &[
    "execute if entity @e[type=armor_stand,x=62,y=-60,z=2,dx=0,dy=1,dz=0]",
    "place template sharp:inside 70 -60 0",
    "execute if entity @e[type=armor_stand,x=70,y=-60,z=0,dx=0,dy=1,dz=0]",
];
const ON_PLATE: &[&str] = &[
    "setblock 68 -60 0 structure_void",
    "summon armor_stand 68.5 -60 0.5 {NoGravity:1b}",
    r#"setblock 68 -60 2 structure_block[mode=save]{mode:"SAVE",name:"sharp:onplate",posX:0,posY:0,posZ:-2,sizeX:1,sizeY:1,sizeZ:1,ignoreEntities:0b}"#,
    "setblock 68 -60 3 redstone_block",
    "setblock 66 -60 0 light_weighted_pressure_plate",
    r#"summon item 66.5 -60 0.5 {Item:{id:"minecraft:stone",count:1},NoGravity:1b,Motion:[0.0d,0.0d,0.0d],PickupDelay:32767}"#,
    r#"setblock 66 -60 2 structure_block[mode=load]{mode:"LOAD",name:"sharp:onplate",posX:0,posY:0,posZ:-2,sizeX:1,sizeY:1,sizeZ:1,ignoreEntities:0b}"#,
    "setblock 66 -60 3 repeater[facing=south,delay=2]",
];
const PLATE_PRESS_TICKS: u64 = 1;
const PLATE_WAIT_TICKS: u64 = 6;
const REPEATER_TICKS: u64 = 4;
const PLATE_DRAIN_TICKS: u64 = 12;
const ON_PLATE_CHECKS: &[&str] = &[
    "execute if entity @e[type=armor_stand,x=66,y=-60,z=0,dx=0,dy=1,dz=0]",
    "execute if block 66 -60 0 light_weighted_pressure_plate[power=2]",
    "kill @e[type=item]",
    "fill 60 -60 0 70 -59 4 air",
];
const CLEAN: &[&str] = &[
    "kill @e[type=armor_stand]",
    "fill 0 -61 -1 54 -55 8 air",
    "fill 0 -61 -1 54 -61 8 grass_block",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "structure-blocks",
        &[(OPERATOR, structures)],
    )
}

fn edit(pos: [i32; 3], update: i32, mode: i32, name: &str) -> StructureBlockEdit {
    StructureBlockEdit {
        pos,
        update,
        mode,
        name: name.to_owned(),
        offset: [2, 0, 2],
        size: [3, 3, 3],
        mirror: 0,
        rotation: 0,
        data: String::new(),
        integrity: 1.0,
        seed: 0,
        ignore_entities: false,
        strict: false,
        show_air: false,
        show_bounding_box: true,
    }
}

fn send(session: &mut Session, label: &str, edit: &StructureBlockEdit) {
    session.step(label, &[play::set_structure_block(edit)], STEP);
}

fn structures(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.attributes_last = true;
    run(session, SETUP);
    run(session, BUILD);
    send(
        session,
        "saves the structure",
        &edit([0, -60, 0], SAVE_AREA, SAVE, "sharp:test"),
    );
    send(
        session,
        "saves with a bad name",
        &edit([0, -60, 0], SAVE_AREA, SAVE, "Bad Name!"),
    );
    send(
        session,
        "loads a missing structure",
        &edit([10, -60, 0], LOAD_AREA, LOAD, "sharp:missing"),
    );
    send(
        session,
        "loads with the wrong size",
        &StructureBlockEdit {
            size: [1, 1, 1],
            ..edit([10, -60, 0], LOAD_AREA, LOAD, "sharp:test")
        },
    );
    run(session, CHECK_SAVE);
    send(
        session,
        "loads rotated and mirrored",
        &StructureBlockEdit {
            rotation: 1,
            mirror: 1,
            ..edit([10, -60, 0], LOAD_AREA, LOAD, "sharp:test")
        },
    );
    run(session, PLACED);
    let decayed = StructureBlockEdit {
        integrity: 0.5,
        seed: 12345,
        ignore_entities: true,
        ..edit([20, -60, 0], LOAD_AREA, LOAD, "sharp:test")
    };
    send(session, "loads with integrity", &decayed);
    run(session, DECAYED);
    run(session, SCAN);
    send(
        session,
        "scans the corners",
        &edit([32, -61, 2], SCAN_AREA, SAVE, "sharp:scan"),
    );
    run(
        session,
        &[
            "data get block 32 -61 2 sizeX",
            "data get block 32 -61 2 posY",
        ],
    );
    send(
        session,
        "scans a corner block",
        &edit([30, -61, 0], SCAN_AREA, CORNER, "sharp:scan"),
    );
    send(
        session,
        "updates only the data",
        &edit([32, -61, 2], UPDATE_DATA, SAVE, "sharp:other"),
    );
    run(session, TRIGGER);
    session.transcript.mask_mob_heads = true;
    run(session, INSIDE);
    step_ticks_on_sync(session, session.transcript.time_syncs + 1, INSIDE_TICKS);
    run(session, INSIDE_CHECKS);
    run(session, ON_PLATE);
    step_ticks_on_sync(
        session,
        session.transcript.time_syncs + 1,
        PLATE_PRESS_TICKS,
    );
    run(
        session,
        &["execute if block 66 -60 0 light_weighted_pressure_plate[power=1]"],
    );
    step_ticks_on_sync(session, session.transcript.time_syncs + 1, PLATE_WAIT_TICKS);
    run(session, &["setblock 66 -60 4 redstone_block"]);
    step_ticks_on_sync(session, session.transcript.time_syncs + 1, REPEATER_TICKS);
    run(session, ON_PLATE_CHECKS);
    step_ticks_on_sync(
        session,
        session.transcript.time_syncs + 1,
        PLATE_DRAIN_TICKS,
    );
    session.transcript.mask_mob_heads = false;
    run(session, CLEAN);
}
