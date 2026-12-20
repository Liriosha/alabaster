use std::env;
use std::fmt::Write;
use std::path::Path;

use serde_json::Value;

use crate::extractor::Extraction;
use crate::read_json;

pub const EXTRACTION: Extraction = Extraction {
    source: "build/RedstoneBlocks.java",
    outputs: &["redstone_blocks.json"],
};
const PUSH_REACTIONS: [(&str, &str); 5] = [
    ("PUSH_PULL", "PushPull"),
    ("PUSH", "Push"),
    ("POPPED", "Popped"),
    ("IMMOVEABLE", "Immoveable"),
    ("IGNORE_ENTITY", "IgnoreEntity"),
];
const RULES: &[(&str, &str)] = &[
    ("RedstoneWireBlock", "Wire"),
    ("RedstoneWallTorchBlock", "WallTorch"),
    ("RedstoneTorchBlock", "Torch"),
    ("RepeaterBlock", "Repeater"),
    ("ComparatorBlock", "Comparator"),
    ("ButtonBlock", "Button"),
    ("BasePressurePlateBlock", "Plate"),
    ("LeverBlock", "Lever"),
    ("ObserverBlock", "Observer"),
    ("TargetBlock", "Target"),
    ("RedstoneLampBlock", "Lamp"),
    ("DoorBlock", "Door"),
    ("TrapDoorBlock", "TrapDoor"),
    ("FenceGateBlock", "FenceGate"),
    ("NoteBlock", "Note"),
    ("DispenserBlock", "Dispenser"),
    ("PistonBaseBlock", "Piston"),
    ("PistonHeadBlock", "PistonHead"),
    ("MovingPistonBlock", "MovingPiston"),
    ("HopperBlock", "Hopper"),
    ("LecternBlock", "Lectern"),
    ("RailBlock", "Rail"),
    ("PoweredRailBlock", "PoweredRail"),
    ("DetectorRailBlock", "DetectorRail"),
    ("BellBlock", "Bell"),
    ("SpongeBlock", "Sponge"),
    ("WetSpongeBlock", "WetSponge"),
    ("AbstractSkullBlock", "Skull"),
    ("TripWireBlock", "Tripwire"),
    ("TripWireHookBlock", "TripwireHook"),
    ("LightningRodBlock", "LightningRod"),
    ("SculkSensorBlock", "SculkSensor"),
    ("TntBlock", "Tnt"),
    ("ChestBlock", "Container"),
    ("BarrelBlock", "Container"),
    ("ShulkerBoxBlock", "Container"),
    ("AbstractFurnaceBlock", "Container"),
    ("BrewingStandBlock", "Container"),
    ("CrafterBlock", "Crafter"),
    ("ChiseledBookShelfBlock", "Container"),
    ("DecoratedPotBlock", "Container"),
    ("JukeboxBlock", "Jukebox"),
    ("CopperBulbBlock", "CopperBulb"),
    ("ShelfBlock", "Shelf"),
    ("TestBlock", "TestBlock"),
    ("CommandBlock", "CommandBlock"),
    ("StructureBlock", "StructureBlock"),
    ("CreakingHeartBlock", "Container"),
    ("CopperGolemStatueBlock", "Container"),
];

pub fn generate(state_count: usize, out: &mut String) {
    let out_dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let extracted = Path::new(&out_dir).join(EXTRACTION.outputs[0]);
    let redstone = read_json(&extracted);
    let blocks: Vec<String> = list(&redstone["blocks"]).iter().map(block).collect();
    writeln!(
        out,
        "pub static REDSTONE_BLOCKS: [RedstoneBlock; {}] = [{}];",
        blocks.len(),
        blocks.join(",")
    )
    .unwrap();
    let states = list(&redstone["states"]);
    assert_eq!(
        states.len(),
        state_count,
        "the redstone extractor and blocks.json disagree on the state count"
    );
    let states: Vec<String> = states.iter().map(state).collect();
    writeln!(
        out,
        "pub static REDSTONE_STATES: [RedstoneState; {}] = [{}];",
        states.len(),
        states.join(",")
    )
    .unwrap();
    let instruments: Vec<String> = list(&redstone["instruments"])
        .iter()
        .map(instrument)
        .collect();
    writeln!(
        out,
        "pub static INSTRUMENTS: [Instrument; {}] = [{}];",
        instruments.len(),
        instruments.join(",")
    )
    .unwrap();
    let pitches: Vec<String> = list(&redstone["pitches"])
        .iter()
        .map(|bits| format!("f32::from_bits({})", number(bits) as u32))
        .collect();
    writeln!(
        out,
        "pub static NOTE_PITCHES: [f32; {}] = [{}];",
        pitches.len(),
        pitches.join(",")
    )
    .unwrap();
}

fn list(value: &Value) -> &Vec<Value> {
    value.as_array().expect("extracted redstone data are lists")
}

fn number(value: &Value) -> i64 {
    value.as_i64().expect("an extracted number")
}

fn flag(value: &Value) -> bool {
    value.as_bool().expect("an extracted flag")
}

fn block(value: &Value) -> String {
    let fields = list(value);
    let [
        classes,
        pressed_ticks,
        click_on,
        click_off,
        arrows,
        instrument,
        push,
    ] = &fields[..]
    else {
        panic!(
            "an extracted redstone block is [classes, pressed ticks, click on, click off, arrows, instrument, push reaction]"
        );
    };
    let push = PUSH_REACTIONS
        .iter()
        .find(|(name, _)| Some(*name) == push.as_str())
        .unwrap_or_else(|| panic!("push reaction {push} is known"))
        .1;
    let rule = list(classes)
        .iter()
        .map(|class| class.as_str().expect("class names are text"))
        .find_map(|class| RULES.iter().find(|(name, _)| *name == class))
        .map_or("Inert", |(_, rule)| rule);
    format!(
        "RedstoneBlock {{ rule: RedstoneRule::{rule}, pressed_ticks: {}, click_on: {}, click_off: {}, arrows: {}, instrument: {}, push: PushReaction::{push} }}",
        number(pressed_ticks),
        number(click_on),
        number(click_off),
        flag(arrows),
        number(instrument),
    )
}

fn state(value: &Value) -> String {
    let fields = list(value);
    let [source, analog] = &fields[..] else {
        panic!("an extracted redstone state is [signal source, analog output]");
    };
    format!(
        "RedstoneState {{ signal_source: {}, analog: {} }}",
        flag(source),
        number(analog)
    )
}

fn instrument(value: &Value) -> String {
    let fields = list(value);
    let [name, tunable, custom, above, sound] = &fields[..] else {
        panic!(
            "an extracted instrument is [name, tunable, custom sound, works above note block, sound]"
        );
    };
    let name = name.as_str().expect("instrument names are text");
    format!(
        "Instrument {{ name: {name:?}, tunable: {}, custom_sound: {}, works_above_note_block: {}, sound: {} }}",
        flag(tunable),
        flag(custom),
        flag(above),
        number(sound),
    )
}
