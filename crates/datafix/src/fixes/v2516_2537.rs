use calcite_nbt::Tag;

use crate::fix::{Cx, FixFn};
use crate::fixes::shared::{namespaced_renamer, rename_blocks, rename_items};
use crate::id::namespaced;
use crate::layout::Ty;
use crate::tables::{JIGSAW_ORIENTATIONS, LEGACY_ATTRIBUTE_RENAMES};
use crate::tag::{
    as_double, get, get_mut, list_of, longs, number_bool, number_int, number_long, remove, set,
    stream, string, text, update,
};

const SOUL_FIRE_ITEMS: &[(&str, &str)] = &[
    ("minecraft:soul_fire_torch", "minecraft:soul_torch"),
    ("minecraft:soul_fire_lantern", "minecraft:soul_lantern"),
];
const SOUL_FIRE_BLOCKS: &[(&str, &str)] = &[
    ("minecraft:soul_fire_torch", "minecraft:soul_torch"),
    (
        "minecraft:soul_fire_wall_torch",
        "minecraft:soul_wall_torch",
    ),
    ("minecraft:soul_fire_lantern", "minecraft:soul_lantern"),
];

pub fn register(out: &mut Vec<(u32, FixFn)>) {
    out.push((25160, |cx| cx.entity("minecraft:villager", gossip_uuids)));
    out.push((25160, |cx| {
        cx.entity("minecraft:zombie_villager", gossip_uuids)
    }));
    out.push((25180, |cx| {
        cx.block_entity("minecraft:jigsaw", |jigsaw| {
            let name = text(get(jigsaw, "attachement_type"))
                .unwrap_or("minecraft:empty")
                .to_owned();
            let pool = text(get(jigsaw, "target_pool"))
                .unwrap_or("minecraft:empty")
                .to_owned();
            set(jigsaw, "name", string(&name));
            set(jigsaw, "target", string(&name));
            remove(jigsaw, "attachement_type");
            set(jigsaw, "pool", string(&pool));
            remove(jigsaw, "target_pool");
        });
    }));
    out.push((25180, |cx| {
        cx.each(Ty::BlockState, |state| {
            if text(get(state, "Name")).is_some_and(|name| namespaced(name) == "minecraft:jigsaw")
                && let Some(properties) = get_mut(state, "Properties")
            {
                let facing = text(get(properties, "facing"))
                    .unwrap_or("north")
                    .to_owned();
                let orientation = JIGSAW_ORIENTATIONS
                    .iter()
                    .find(|(old, _)| *old == facing)
                    .map_or(facing.as_str(), |(_, new)| new)
                    .to_owned();
                remove(properties, "facing");
                set(properties, "orientation", string(&orientation));
            }
        });
    }));
    out.push((25230, legacy_attribute_names));
    out.push((25270, |cx| {
        cx.each(Ty::Chunk, |chunk| {
            if let Some(level) = get_mut(chunk, "Level") {
                align_sections(level);
                align_heightmaps(level);
            }
        });
    }));
    out.push((25280, |cx| {
        rename_items(cx, namespaced_renamer(SOUL_FIRE_ITEMS))
    }));
    out.push((25280, |cx| {
        rename_blocks(cx, namespaced_renamer(SOUL_FIRE_BLOCKS))
    }));
    out.push((25290, |cx| {
        cx.entity("minecraft:strider", |strider| {
            if number_bool(get(strider, "NoGravity"), false) {
                set(strider, "NoGravity", Tag::Byte(0));
            }
        });
    }));
    out.push((25310, |cx| {
        cx.each(Ty::BlockState, |state| {
            if text(get(state, "Name")) == Some("minecraft:redstone_wire")
                && let Some(properties) = get_mut(state, "Properties")
            {
                redstone_connections(properties);
            }
        });
    }));
    out.push((25330, |cx| {
        cx.entity("minecraft:villager", |villager| {
            update(villager, "Attributes", |attributes| {
                Tag::List(
                    list_of(Some(&attributes))
                        .into_iter()
                        .map(|mut attribute| {
                            if text(get(&attribute, "Name")) == Some("generic.follow_range")
                                && as_double(get(&attribute, "Base"), 0.0) == 16.0
                            {
                                set(&mut attribute, "Base", Tag::Double(48.0));
                            }
                            attribute
                        })
                        .collect(),
                )
            });
        });
    }));
    out.push((25350, |cx| {
        cx.entity("minecraft:shulker", |shulker| {
            let mut rotation: Vec<f64> = list_of(get(shulker, "Rotation"))
                .iter()
                .map(|value| as_double(Some(value), 180.0))
                .collect();
            if let Some(first) = rotation.first_mut() {
                *first -= 180.0;
                set(
                    shulker,
                    "Rotation",
                    Tag::List(rotation.into_iter().map(Tag::Double).collect()),
                );
            }
        });
    }));
    out.push((25370, |cx| {
        cx.each(Ty::Player, |player| {
            update(player, "Dimension", legacy_dimension)
        });
        cx.each(Ty::SavedMapData, |map| {
            if let Some(data) = get_mut(map, "data") {
                update(data, "dimension", legacy_dimension);
            }
        });
    }));
}

fn gossip_uuids(villager: &mut Tag) {
    update(villager, "Gossips", |gossips| match stream(&gossips) {
        Some(items) => Tag::List(
            items
                .into_iter()
                .map(|mut gossip| {
                    let most = number_long(get(&gossip, "TargetMost"), 0);
                    let least = number_long(get(&gossip, "TargetLeast"), 0);
                    if most != 0 && least != 0 {
                        remove(&mut gossip, "TargetMost");
                        remove(&mut gossip, "TargetLeast");
                        set(
                            &mut gossip,
                            "Target",
                            Tag::IntArray(vec![
                                (most >> 32) as i32,
                                most as i32,
                                (least >> 32) as i32,
                                least as i32,
                            ]),
                        );
                    }
                    gossip
                })
                .collect(),
        ),
        None => gossips,
    });
}

fn legacy_attribute(name: &mut Tag) {
    if let Tag::String(id) = name
        && let Some((_, new)) = LEGACY_ATTRIBUTE_RENAMES
            .iter()
            .find(|(old, _)| *old == id.as_str())
    {
        *id = (*new).to_owned();
    }
}

fn rename_list_field(tag: &mut Tag, list: &str, field: &str) {
    update(tag, list, |items| match stream(&items) {
        Some(mut items) => {
            for item in &mut items {
                if let Some(name) = get_mut(item, field) {
                    legacy_attribute(name);
                }
            }
            Tag::List(items)
        }
        None => items,
    });
}

fn legacy_attribute_names(cx: &mut Cx) {
    cx.each(Ty::ItemStack, |stack| {
        if let Some(tag) = get_mut(stack, "tag") {
            rename_list_field(tag, "AttributeModifiers", "AttributeName");
        }
    });
    cx.each(Ty::Entity, |entity| {
        rename_list_field(entity, "Attributes", "Name")
    });
    cx.each(Ty::Player, |player| {
        rename_list_field(player, "Attributes", "Name")
    });
}

fn ceil_log2(value: usize) -> u32 {
    if value <= 1 {
        0
    } else {
        usize::BITS - (value - 1).leading_zeros()
    }
}

fn align_sections(level: &mut Tag) {
    let Some(Tag::List(sections)) = get_mut(level, "Sections") else {
        return;
    };
    for section in sections {
        let bits = match get(section, "Palette").and_then(stream) {
            Some(palette) => ceil_log2(palette.len()).max(4),
            None => 0,
        };
        if bits != 0 && !bits.is_power_of_two() {
            update(section, "BlockStates", |states| {
                Tag::LongArray(add_padding(4096, bits, &longs(&states)))
            });
        }
    }
}

fn align_heightmaps(level: &mut Tag) {
    if let Some(Tag::Compound(heightmaps)) = get_mut(level, "Heightmaps") {
        for heightmap in heightmaps.values_mut() {
            *heightmap = Tag::LongArray(add_padding(256, 9, &longs(heightmap)));
        }
    }
}

fn add_padding(size: usize, bits: u32, data: &[i64]) -> Vec<i64> {
    if data.is_empty() {
        return Vec::new();
    }
    let bits = bits as usize;
    let mask = (1u64 << bits) - 1;
    let per_long = 64 / bits;
    let mut result = vec![0i64; size.div_ceil(per_long)];
    let mut output_index = 0;
    let mut output_start = 0;
    let mut output: u64 = 0;
    let mut current_index = 0;
    let mut current = data[0] as u64;
    let mut next = data.get(1).map_or(0, |&value| value as u64);
    for index in 0..size {
        let position = index * bits;
        let start = position >> 6;
        let end = ((index + 1) * bits - 1) >> 6;
        let start_bit = position ^ (start << 6);
        if start != current_index {
            current = next;
            next = data.get(start + 1).map_or(0, |&value| value as u64);
            current_index = start;
        }
        let value = if start == end {
            current >> start_bit & mask
        } else {
            (current >> start_bit | next << (64 - start_bit)) & mask
        };
        let output_end = output_start + bits;
        if output_end >= 64 {
            result[output_index] = output as i64;
            output_index += 1;
            output = value;
            output_start = bits;
        } else {
            output |= value << output_start;
            output_start = output_end;
        }
    }
    if output != 0 {
        result[output_index] = output as i64;
    }
    result
}

fn redstone_connections(properties: &mut Tag) {
    let side = |name: &str| text(get(properties, name)).unwrap_or("none").to_owned();
    let (east, west, north, south) = (side("east"), side("west"), side("north"), side("south"));
    let connected = |value: &str| value != "none";
    let east_west = connected(&east) || connected(&west);
    let north_south = connected(&north) || connected(&south);
    let fixed = [
        (
            "east",
            if !connected(&east) && !north_south {
                "side".to_owned()
            } else {
                east.clone()
            },
        ),
        (
            "west",
            if !connected(&west) && !north_south {
                "side".to_owned()
            } else {
                west.clone()
            },
        ),
        (
            "north",
            if !connected(&north) && !east_west {
                "side".to_owned()
            } else {
                north.clone()
            },
        ),
        (
            "south",
            if !connected(&south) && !east_west {
                "side".to_owned()
            } else {
                south.clone()
            },
        ),
    ];
    for (name, value) in fixed {
        if get(properties, name).is_some() {
            set(properties, name, string(&value));
        }
    }
}

fn legacy_dimension(id: Tag) -> Tag {
    if !crate::tag::is_number(&id) {
        return id;
    }
    string(match number_int(Some(&id), 0) {
        -1 => "minecraft:the_nether",
        1 => "minecraft:the_end",
        _ => "minecraft:overworld",
    })
}
