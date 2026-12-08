use calcite_nbt::Tag;

use crate::fix::{Cx, FixFn};
use crate::fixes::shared::{rename_blocks, rename_items, typed_value};
use crate::id::namespaced;
use crate::layout::{Schema, Shape, Ty};
use crate::tables::{COPPER_RENAMES, GRIMSTONE_RENAMES, WAXED_COPPER_RENAMES};
use crate::tag::{
    as_string, boolean, compound, fix_string_field, get, get_mut, number_bool, number_int, remove,
    set, stream, string, text, update,
};

const PIECE_TYPES: &[&str] = &[
    "minecraft:jigsaw",
    "minecraft:nvi",
    "minecraft:pcp",
    "minecraft:bastionremnant",
    "minecraft:runtime",
];
const FEATURES: &[&str] = &[
    "minecraft:tree",
    "minecraft:flower",
    "minecraft:block_pile",
    "minecraft:random_patch",
];
const INCREASED_HEIGHT: &str = "has_increased_height_already";

pub fn register(out: &mut Vec<(u32, FixFn)>) {
    out.push((26790, |cx| cx.each(Ty::BlockState, cauldron)));
    out.push((26800, |cx| {
        rename_items(
            cx,
            renames(&[("minecraft:grass_path", "minecraft:dirt_path")]),
        )
    }));
    out.push((26800, |cx| {
        rename_blocks(
            cx,
            renames(&[("minecraft:grass_path", "minecraft:dirt_path")]),
        )
    }));
    out.push((26900, |cx| rename_items(cx, renames(COPPER_RENAMES))));
    out.push((26900, |cx| rename_blocks(cx, renames(COPPER_RENAMES))));
    out.push((26910, |cx| rename_items(cx, renames(WAXED_COPPER_RENAMES))));
    out.push((26910, |cx| rename_blocks(cx, renames(WAXED_COPPER_RENAMES))));
    out.push((26930, |cx| add_flag(cx, INCREASED_HEIGHT, false)));
    out.push((26960, |cx| rename_items(cx, renames(GRIMSTONE_RENAMES))));
    out.push((26960, |cx| rename_blocks(cx, renames(GRIMSTONE_RENAMES))));
    out.push((27000, |cx| {
        rename_blocks(
            cx,
            renames(&[
                ("minecraft:cave_vines_head", "minecraft:cave_vines"),
                ("minecraft:cave_vines_body", "minecraft:cave_vines_plant"),
            ]),
        );
    }));
    out.push((27010, |cx| {
        cx.each(Ty::StructureFeature, |feature| {
            update(feature, "Children", fix_children)
        })
    }));
    out.push((27020, |cx| {
        for id in [
            "minecraft:arrow",
            "minecraft:spectral_arrow",
            "minecraft:trident",
        ] {
            cx.entity(id, arrow_pickup);
        }
    }));
    out.push((27070, |cx| add_flag(cx, INCREASED_HEIGHT, true)));
    out.push((27100, |cx| {
        rename_stats(cx, &[("minecraft:play_one_minute", "minecraft:play_time")])
    }));
    out.push((27170, |cx| {
        rename_items(
            cx,
            renames(&[(
                "minecraft:azalea_leaves_flowers",
                "minecraft:flowering_azalea_leaves",
            )]),
        )
    }));
    out.push((27170, |cx| {
        rename_blocks(
            cx,
            renames(&[(
                "minecraft:azalea_leaves_flowers",
                "minecraft:flowering_azalea_leaves",
            )]),
        )
    }));
    out.push((28250, |cx| add_flag(cx, INCREASED_HEIGHT, false)));
    out.push((28310, |cx| {
        let input = cx.input();
        cx.each(Ty::UntaggedSpawner, |spawner| spawner_data(input, spawner));
    }));
}

pub fn renames(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    move |id| {
        let key = namespaced(id);
        pairs
            .iter()
            .find(|(old, _)| *old == key)
            .map(|(_, new)| (*new).to_owned())
    }
}

fn cauldron(state: &mut Tag) {
    if text(get(state, "Name")) != Some("minecraft:cauldron") {
        return;
    }
    let level = get(state, "Properties").and_then(|properties| get(properties, "level"));
    if text(level).unwrap_or("0") == "0" {
        remove(state, "Properties");
    } else {
        set(state, "Name", string("minecraft:water_cauldron"));
    }
}

fn add_flag(cx: &mut Cx, flag: &str, value: bool) {
    cx.each(Ty::WorldGenSettings, |settings| {
        if get(settings, flag).is_none() {
            set(settings, flag, boolean(value));
        }
    });
}

fn fix_children(children: Tag) -> Tag {
    match stream(&children) {
        Some(items) => Tag::List(items.into_iter().map(fix_child).collect()),
        None => children,
    }
}

fn fix_child(mut child: Tag) -> Tag {
    let id = as_string(get(&child, "id"), "");
    if !PIECE_TYPES.contains(&id.as_str()) {
        return child;
    }
    let element_type = get(&child, "pool_element").and_then(|pool| get(pool, "element_type"));
    if as_string(element_type, "") != "minecraft:feature_pool_element" {
        return child;
    }
    if let Some(pool) = get_mut(&mut child, "pool_element") {
        update(pool, "feature", |feature| match replacement(&feature) {
            Some(id) => string(id),
            None => feature,
        });
    }
    child
}

fn at<'a>(value: &'a Tag, path: &[&str]) -> &'a str {
    let mut current = get(value, path[0]);
    for element in &path[1..] {
        current = match element
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
            .and_then(|index| index.parse::<usize>().ok())
        {
            Some(index) => match current {
                Some(Tag::List(items)) => items.get(index),
                _ => None,
            },
            None => current.and_then(|tag| get(tag, element)),
        };
    }
    text(current).unwrap_or("")
}

fn replacement(value: &Tag) -> Option<&'static str> {
    let kind = at(value, &["type"]);
    let name = at(value, &["name"]);
    let provider = at(value, &["config", "state_provider", "type"]);
    let state = at(value, &["config", "state_provider", "state", "Name"]);
    let first_weighted = at(
        value,
        &["config", "state_provider", "entries", "[0]", "data", "Name"],
    );
    let foliage = at(value, &["config", "foliage_placer", "type"]);
    let leaves = at(value, &["config", "leaves_provider", "state", "Name"]);
    let feature = if !kind.is_empty() {
        kind
    } else if name.is_empty() {
        return None;
    } else if name == "minecraft:normal_tree" {
        "minecraft:tree"
    } else {
        name
    };
    if !FEATURES.contains(&feature) {
        return None;
    }
    match feature {
        "minecraft:random_patch" => match provider {
            "minecraft:simple_state_provider" => match state {
                "minecraft:sweet_berry_bush" => Some("minecraft:patch_berry_bush"),
                "minecraft:cactus" => Some("minecraft:patch_cactus"),
                _ => None,
            },
            "minecraft:weighted_state_provider"
                if matches!(first_weighted, "minecraft:grass" | "minecraft:fern") =>
            {
                Some("minecraft:patch_taiga_grass")
            }
            _ => None,
        },
        "minecraft:block_pile" => match provider {
            "minecraft:simple_state_provider" | "minecraft:rotated_block_provider" => match state {
                "minecraft:hay_block" => Some("minecraft:pile_hay"),
                "minecraft:melon" => Some("minecraft:pile_melon"),
                "minecraft:snow" => Some("minecraft:pile_snow"),
                _ => None,
            },
            "minecraft:weighted_state_provider" => match first_weighted {
                "minecraft:packed_ice" | "minecraft:blue_ice" => Some("minecraft:pile_ice"),
                "minecraft:jack_o_lantern" | "minecraft:pumpkin" => Some("minecraft:pile_pumpkin"),
                _ => None,
            },
            _ => None,
        },
        "minecraft:flower" => Some("minecraft:flower_plain"),
        _ => match foliage {
            "minecraft:acacia_foliage_placer" => Some("minecraft:acacia"),
            "minecraft:blob_foliage_placer" if leaves == "minecraft:oak_leaves" => {
                Some("minecraft:oak")
            }
            "minecraft:pine_foliage_placer" => Some("minecraft:pine"),
            "minecraft:spruce_foliage_placer" => Some("minecraft:spruce"),
            _ => None,
        },
    }
}

fn arrow_pickup(arrow: &mut Tag) {
    if get(arrow, "pickup").is_some() {
        return;
    }
    let from_player = number_bool(get(arrow, "player"), true);
    set(arrow, "pickup", Tag::Byte(from_player.into()));
    remove(arrow, "player");
}

fn rename_stats(cx: &mut Cx, pairs: &'static [(&'static str, &'static str)]) {
    let rename = |id: &str| {
        pairs
            .iter()
            .find(|(old, _)| *old == id)
            .map_or_else(|| id.to_owned(), |(_, new)| (*new).to_owned())
    };
    cx.each(Ty::Stats, |stats| {
        if let Some(Tag::Compound(custom)) =
            get_mut(stats, "stats").and_then(|stats| get_mut(stats, "minecraft:custom"))
        {
            let old = std::mem::take(custom);
            *custom = old
                .into_iter()
                .map(|(id, value)| (rename(&id), value))
                .collect();
        }
    });
    cx.each(Ty::Objective, |objective| {
        if let Some(criteria) = get_mut(objective, "CriteriaType")
            && text(get(criteria, "type")) == Some("minecraft:custom")
        {
            fix_string_field(criteria, "id", rename);
        }
    });
}

fn spawner_data(input: &Schema, spawner: &mut Tag) {
    let shape = Shape::Ref(Ty::UntaggedSpawner);
    if typed_value(input, &shape, spawner, "SpawnData").is_some()
        && let Some(data) = remove(spawner, "SpawnData")
    {
        set(spawner, "SpawnData", compound([("entity", data)]));
    }
    if typed_value(input, &shape, spawner, "SpawnPotentials").is_some()
        && let Some(potentials) = remove(spawner, "SpawnPotentials")
    {
        let entries = stream(&potentials)
            .unwrap_or_default()
            .into_iter()
            .map(weighted_entry)
            .collect();
        set(spawner, "SpawnPotentials", Tag::List(entries));
    }
}

fn weighted_entry(mut entry: Tag) -> Tag {
    let weight = number_int(get(&entry, "Weight"), 1);
    let entity = remove(&mut entry, "Entity").unwrap_or(Tag::Byte(0));
    remove(&mut entry, "Weight");
    set(&mut entry, "entity", entity);
    compound([("weight", Tag::Int(weight)), ("data", entry)])
}
