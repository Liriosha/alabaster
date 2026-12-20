use std::collections::HashMap;

use calcite_nbt::{Compound, Tag};

use crate::fix::{Cx, FixFn};
use crate::fixes::shared::{field_shape, rename_advancements, typed_value};
use crate::fixes::v2679_2831::renames;
use crate::fixes::v2832::PalettedContainer;
use crate::id::namespaced;
use crate::layout::{Schema, Shape, Ty};
use crate::read::reread;
use crate::tables::{
    ALWAYS_WATERLOGGED, CAVES_AND_CLIFFS_BIOMES, STRUCTURE_CONVERSIONS, StructureConversion,
};
use crate::tag::{
    as_string, compound, get, get_mut, list_of, longs, number_bool, number_int, remove,
    rename_field, set, string, text, update,
};

const OLD_CUSTOM_WORLDS: &str =
    "net.minecraft.nbt.NbtFormatException: Unable load old custom worlds.";

pub fn register(out: &mut Vec<(u32, FixFn)>) {
    out.push((28330, disallow_old_custom_worlds));
    out.push((28380, |cx| rename_biomes(cx, CAVES_AND_CLIFFS_BIOMES)));
    out.push((28410, |cx| {
        let input = cx.input();
        cx.each(Ty::Chunk, |chunk| proto_tick_lists(input, chunk));
    }));
    out.push((28420, |cx| {
        let input = cx.input();
        cx.each(Ty::Chunk, |chunk| chunk_renames(input, chunk));
    }));
    out.push((28430, |cx| {
        let input = cx.input();
        cx.each(Ty::Chunk, |chunk| overreaching_ticks(input, chunk));
    }));
    out.push((28430, |cx| {
        rename_biomes(cx, &[("minecraft:deep_warm_ocean", "minecraft:warm_ocean")])
    }));
    out.push((28460, |cx| {
        rename_advancements(
            cx,
            renames(&[
                (
                    "minecraft:husbandry/play_jukebox_in_meadows",
                    "minecraft:adventure/play_jukebox_in_meadows",
                ),
                (
                    "minecraft:adventure/caves_and_cliff",
                    "minecraft:adventure/fall_from_world_height",
                ),
                (
                    "minecraft:adventure/ride_strider_in_overworld_lava",
                    "minecraft:nether/ride_strider_in_overworld_lava",
                ),
            ]),
        );
    }));
    out.push((28520, disallow_old_custom_worlds));
    out.push((29670, |cx| {
        let input = cx.input();
        cx.each(Ty::WorldGenSettings, |settings| {
            if let Some(Tag::Compound(dimensions)) = get_mut(settings, "dimensions") {
                for dimension in dimensions.values_mut() {
                    if let Some(settings) = get_mut(dimension, "generator")
                        .and_then(|generator| get_mut(generator, "settings"))
                    {
                        update(settings, "structures", |structures| {
                            flattened_structures(&structures)
                        });
                    }
                }
            }
            reread(input, Ty::WorldGenSettings, settings);
        });
    }));
    out.push((29700, |cx| {
        let input = cx.input();
        cx.each(Ty::Chunk, |chunk| {
            configured_structures(chunk);
            reread(input, Ty::Chunk, chunk);
        });
    }));
}

fn disallow_old_custom_worlds(cx: &mut Cx) {
    let mut refused = false;
    cx.each(Ty::WorldGenSettings, |settings| {
        refused |= has_old_custom_dimension(settings)
    });
    if refused {
        cx.refuse(OLD_CUSTOM_WORLDS);
    }
}

fn has_old_custom_dimension(settings: &Tag) -> bool {
    match get(settings, "dimensions") {
        Some(Tag::Compound(dimensions)) => dimensions
            .values()
            .any(|dimension| !matches!(get(dimension, "type"), Some(Tag::String(_)))),
        _ => false,
    }
}

fn proto_tick_lists(input: &Schema, chunk: &mut Tag) {
    let Some(level_shape) = field_shape(input, input.ty(Ty::Chunk), "Level") else {
        return;
    };
    let Some(level) = get_mut(chunk, "Level") else {
        return;
    };
    rename_field(level, "LiquidTicks", "fluid_ticks");
    let mut lowest = 0;
    let mut containers: HashMap<i32, PalettedContainer> = HashMap::new();
    if let Some(sections) = typed_value(input, level_shape, level, "Sections")
        && let Some(Shape::List(section_shape)) = field_shape(input, level_shape, "Sections")
    {
        for section in list_of(Some(sections)) {
            let y = number_int(get(&section, "Y"), i32::MAX);
            if y == i32::MAX {
                continue;
            }
            if typed_value(input, section_shape, &section, "biomes").is_some() {
                lowest = lowest.min(y);
            }
            if let Some(states) = typed_value(input, section_shape, &section, "block_states") {
                let palette = field_shape(input, section_shape, "block_states")
                    .and_then(|shape| typed_value(input, shape, states, "palette"));
                let data = get(states, "data").map(longs).unwrap_or_default();
                containers.insert(y, PalettedContainer::new(list_of(palette), data));
            }
        }
    }
    let min_y = lowest as i8;
    update(level, "yPos", |_| Tag::Byte(min_y));
    if typed_value(input, level_shape, level, "TileTicks").is_some()
        || get(level, "fluid_ticks").is_some()
    {
        return;
    }
    let x = number_int(get(level, "xPos"), 0);
    let z = number_int(get(level, "zPos"), 0);
    let fluid_ticks = tick_list(level, &containers, min_y, x, z, "LiquidsToBeTicked", liquid);
    let block_ticks = tick_list(level, &containers, min_y, x, z, "ToBeTicked", block);
    set(level, "TileTicks", block_ticks);
    remove(level, "ToBeTicked");
    remove(level, "LiquidsToBeTicked");
    set(level, "fluid_ticks", fluid_ticks);
}

fn tick_list(
    level: &Tag,
    containers: &HashMap<i32, PalettedContainer>,
    min_y: i8,
    x: i32,
    z: i32,
    key: &str,
    kind: fn(Option<&Tag>) -> String,
) -> Tag {
    let mut ticks = Vec::new();
    for (index, section) in list_of(get(level, key)).iter().enumerate() {
        let y = index as i32 + i32::from(min_y);
        let container = containers.get(&y);
        for position in list_of(Some(section)) {
            let position = i32::from(number_int(Some(&position), -1) as i16);
            if position <= 0 {
                continue;
            }
            let (dx, dy, dz) = (position & 15, position >> 4 & 15, position >> 8 & 15);
            let state = container
                .and_then(|container| container.get(dx as usize, dy as usize, dz as usize));
            ticks.push(compound([
                ("i", string(&kind(state))),
                ("x", Tag::Int(x.wrapping_mul(16).wrapping_add(dx))),
                ("y", Tag::Int(y.wrapping_mul(16).wrapping_add(dy))),
                ("z", Tag::Int(z.wrapping_mul(16).wrapping_add(dz))),
                ("t", Tag::Int(0)),
                ("p", Tag::Int(0)),
            ]));
        }
    }
    Tag::List(ticks)
}

fn block(state: Option<&Tag>) -> String {
    namespaced(&as_string(
        state.and_then(|state| get(state, "Name")),
        "minecraft:air",
    ))
}

fn liquid(state: Option<&Tag>) -> String {
    let Some(state) = state else {
        return "minecraft:empty".to_owned();
    };
    let name = as_string(get(state, "Name"), "");
    let property = |key: &str| get(state, "Properties").and_then(|properties| get(properties, key));
    let still = number_int(property("level"), 0) == 0;
    match name.as_str() {
        "minecraft:water" => {
            if still {
                "minecraft:water"
            } else {
                "minecraft:flowing_water"
            }
        }
        "minecraft:lava" => {
            if still {
                "minecraft:lava"
            } else {
                "minecraft:flowing_lava"
            }
        }
        other
            if ALWAYS_WATERLOGGED.contains(&other)
                || number_bool(property("waterlogged"), false) =>
        {
            "minecraft:water"
        }
        _ => "minecraft:empty",
    }
    .to_owned()
}

fn rename_biomes(cx: &mut Cx, pairs: &'static [(&'static str, &'static str)]) {
    let rename = renames(pairs);
    cx.each(Ty::Biome, |biome| {
        if let Tag::String(id) = biome
            && let Some(new) = rename(id)
        {
            *id = new;
        }
    });
}

const LEVEL_RENAMES: [(&str, &str); 5] = [
    ("TileEntities", "block_entities"),
    ("TileTicks", "block_ticks"),
    ("Entities", "entities"),
    ("Sections", "sections"),
    ("Structures", "structures"),
];

fn chunk_renames(input: &Schema, chunk: &mut Tag) {
    let Some(level_shape) = field_shape(input, input.ty(Ty::Chunk), "Level") else {
        return;
    };
    let Some(level) = get(chunk, "Level") else {
        return;
    };
    let typed: Vec<bool> = LEVEL_RENAMES
        .iter()
        .map(|(old, _)| typed_value(input, level_shape, level, old).is_some())
        .collect();
    let starts_typed = typed_value(input, level_shape, level, "Structures")
        .zip(field_shape(input, level_shape, "Structures"))
        .is_some_and(|(structures, shape)| {
            typed_value(input, shape, structures, "Starts").is_some()
        });
    let Some(Tag::Compound(mut level)) = remove(chunk, "Level") else {
        return;
    };
    let Tag::Compound(root) = chunk else { return };
    let mut merged: Compound = std::mem::take(root);
    for (name, value) in level.iter() {
        merged.insert(name.to_owned(), value.clone());
    }
    let mut moved = Vec::new();
    for ((old, new), typed) in LEVEL_RENAMES.into_iter().zip(typed) {
        merged.remove(old);
        if typed && let Some(mut value) = level.remove(old) {
            if old == "Structures" {
                let starts = remove(&mut value, "Starts");
                if starts_typed && let Some(starts) = starts {
                    set(&mut value, "starts", starts);
                }
            }
            moved.push((new, value));
        }
    }
    merged.remove("Level");
    for (name, value) in moved {
        merged.insert(name.to_owned(), value);
    }
    *root = merged;
}

fn overreaching_ticks(input: &Schema, chunk: &mut Tag) {
    let block_ticks = typed_value(input, input.ty(Ty::Chunk), chunk, "block_ticks").cloned();
    let x = number_int(get(chunk, "xPos"), 0);
    let z = number_int(get(chunk, "zPos"), 0);
    let fluid_ticks = get(chunk, "fluid_ticks").cloned();
    extract_overreaching(chunk, x, z, block_ticks, "neighbor_block_ticks");
    extract_overreaching(chunk, x, z, fluid_ticks, "neighbor_fluid_ticks");
}

fn extract_overreaching(
    chunk: &mut Tag,
    chunk_x: i32,
    chunk_z: i32,
    ticks: Option<Tag>,
    name: &str,
) {
    let Some(ticks) = ticks else { return };
    let overreaching: Vec<Tag> = list_of(Some(&ticks))
        .into_iter()
        .filter(|tick| {
            let distance_x = chunk_x
                .wrapping_sub(number_int(get(tick, "x"), 0) >> 4)
                .wrapping_abs();
            let distance_z = chunk_z
                .wrapping_sub(number_int(get(tick, "z"), 0) >> 4)
                .wrapping_abs();
            (distance_x != 0 || distance_z != 0) && distance_x <= 1 && distance_z <= 1
        })
        .collect();
    if overreaching.is_empty() {
        return;
    }
    let mut upgrade = get(chunk, "UpgradeData")
        .cloned()
        .unwrap_or_else(|| Tag::Compound(Compound::new()));
    set(&mut upgrade, name, Tag::List(overreaching));
    set(chunk, "UpgradeData", upgrade);
}

fn flattened_structures(input: &Tag) -> Tag {
    let mut structures = match get(input, "structures") {
        None => Tag::Compound(Compound::new()),
        Some(Tag::Compound(entries)) => {
            let mut entries = entries.copy();
            for structure in entries.values_mut() {
                set(structure, "type", string("minecraft:random_spread"));
            }
            Tag::Compound(entries)
        }
        Some(other) => other.clone(),
    };
    if let Some(stronghold) = get(input, "stronghold") {
        let mut stronghold = stronghold.clone();
        set(
            &mut stronghold,
            "type",
            string("minecraft:concentric_rings"),
        );
        set(&mut structures, "minecraft:stronghold", stronghold);
    }
    structures
}

fn configured_structures(chunk: &mut Tag) {
    let Some(structures) = get(chunk, "structures") else {
        return;
    };
    let starts = get(structures, "starts").map(|starts| configured_starts(starts, chunk));
    let references =
        get(structures, "References").map(|references| configured_references(references, chunk));
    let Some(structures) = get_mut(chunk, "structures") else {
        return;
    };
    if let Some(starts) = starts {
        set(structures, "starts", starts);
    }
    if let Some(references) = references {
        set(structures, "References", references);
    }
}

fn configured_starts(starts: &Tag, chunk: &Tag) -> Tag {
    let mut out = Compound::new();
    if let Tag::Compound(entries) = starts {
        for (key, start) in entries.iter_java_order() {
            if as_string(get(start, "id"), "INVALID") == "INVALID" {
                continue;
            }
            if let Some(id) = configured_id(key, chunk)
                && !out.contains_key(&id)
            {
                let mut start = start.clone();
                set(&mut start, "id", string(&id));
                out.insert(id, start);
            }
        }
    }
    Tag::Compound(out)
}

fn configured_references(references: &Tag, chunk: &Tag) -> Tag {
    let mut out = Compound::new();
    if let Tag::Compound(entries) = references {
        for (key, list) in entries.iter_java_order() {
            if longs(list).is_empty() {
                continue;
            }
            let Some(id) = configured_id(key, chunk) else {
                continue;
            };
            let merged = match out.get(&id) {
                Some(old) => Tag::LongArray(longs(old).into_iter().chain(longs(list)).collect()),
                None => list.clone(),
            };
            out.insert(id, merged);
        }
    }
    Tag::Compound(out)
}

fn configured_id(key: &str, chunk: &Tag) -> Option<String> {
    let key = key.to_lowercase();
    let &(_, fallback, mapping): &StructureConversion = STRUCTURE_CONVERSIONS
        .iter()
        .find(|(name, _, _)| *name == key)?;
    if mapping.is_empty() {
        return Some(fallback.to_owned());
    }
    let mut matches: Vec<(&str, i32)> = Vec::new();
    for section in list_of(get(chunk, "sections")) {
        for biome in list_of(get(&section, "biomes").and_then(|biomes| get(biomes, "palette"))) {
            let name = text(Some(&biome)).unwrap_or("");
            if let Some((_, id)) = mapping.iter().find(|(known, _)| *known == name) {
                match matches.iter_mut().find(|(known, _)| known == id) {
                    Some((_, count)) => *count += 1,
                    None => matches.push((id, 1)),
                }
            }
        }
    }
    let mut best: Option<(&str, i32)> = None;
    for (id, count) in matches {
        if best.is_none_or(|(_, top)| count > top) {
            best = Some((id, count));
        }
    }
    Some(best.map_or(fallback, |(id, _)| id).to_owned())
}
