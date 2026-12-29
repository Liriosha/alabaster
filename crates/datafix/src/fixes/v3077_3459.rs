use calcite_nbt::{Compound, Tag};

use crate::fix::{Cx, FixFn, has_id};
use crate::fixes::shared::{remove_feature_flags, rename_items};
use crate::fixes::v3564_3814::{block_pos, typed_field};
use crate::id::namespaced;
use crate::layout::{Registry, Ty};
use crate::raw::restore;
use crate::read::{reread, typed};
use crate::tables::{
    CAT_ADVANCEMENT_VARIANTS, CAT_VARIANTS, GAME_EVENT_RENAMES, POTTERY_SHARDS, SPAWN_EGGS,
};
use crate::tag::{
    boolean, compound, get, get_mut, list_of, number_bool, number_int, remove, rename_field, set,
    stream, string, text, update,
};

const GOAT_HORN_INSTRUMENTS: [&str; 8] = [
    "minecraft:ponder_goat_horn",
    "minecraft:sing_goat_horn",
    "minecraft:seek_goat_horn",
    "minecraft:feel_goat_horn",
    "minecraft:admire_goat_horn",
    "minecraft:call_goat_horn",
    "minecraft:yearn_goat_horn",
    "minecraft:dream_goat_horn",
];

pub const POTION_ITEMS: [&str; 4] = [
    "minecraft:potion",
    "minecraft:splash_potion",
    "minecraft:lingering_potion",
    "minecraft:tipped_arrow",
];

pub const SIGN_FIELDS_TO_DROP: [&str; 10] = [
    "Text1",
    "Text2",
    "Text3",
    "Text4",
    "FilteredText1",
    "FilteredText2",
    "FilteredText3",
    "FilteredText4",
    "Color",
    "GlowingText",
];

const POTTERY_SHARD_RENAMES: [(&str, &str); 4] = [
    (
        "minecraft:pottery_shard_archer",
        "minecraft:archer_pottery_shard",
    ),
    (
        "minecraft:pottery_shard_prize",
        "minecraft:prize_pottery_shard",
    ),
    (
        "minecraft:pottery_shard_arms_up",
        "minecraft:arms_up_pottery_shard",
    ),
    (
        "minecraft:pottery_shard_skull",
        "minecraft:skull_pottery_shard",
    ),
];

pub fn register(out: &mut Vec<(u32, FixFn)>) {
    out.push((30770, |cx| {
        cx.each(Ty::Chunk, |chunk| {
            if !number_bool(get(chunk, "isLightOn"), false) {
                delete_section_light(chunk);
            }
        });
    }));
    out.push((30840, |cx| {
        cx.rename(Ty::GameEventName, |id| {
            GAME_EVENT_RENAMES
                .iter()
                .find(|(old, _)| *old == id)
                .map(|(_, new)| *new)
        })
    }));
    out.push((30860, |cx| {
        entity_variant(cx, "minecraft:cat", "CatType", |n| {
            Some(
                CAT_VARIANTS
                    .iter()
                    .find(|(id, _)| *id == n)
                    .map_or("minecraft:tabby", |(_, name)| *name),
            )
        })
    }));
    out.push((30860, |cx| {
        rename_criteria(cx, "minecraft:husbandry/complete_catalogue", |key| {
            lookup(CAT_ADVANCEMENT_VARIANTS, key)
        })
    }));
    out.push((30870, |cx| {
        entity_variant(cx, "minecraft:frog", "Variant", |n| match n {
            0 => Some("minecraft:temperate"),
            1 => Some("minecraft:warm"),
            2 => Some("minecraft:cold"),
            _ => None,
        });
    }));
    out.push((30900, |cx| {
        cx.entity("minecraft:painting", |painting| {
            rename_field(painting, "Motive", "variant");
            rename_field(painting, "Facing", "facing");
        });
    }));
    out.push((30930, |cx| {
        cx.entity("minecraft:goat", |goat| {
            set(goat, "HasLeftHorn", boolean(true));
            set(goat, "HasRightHorn", boolean(true));
        });
    }));
    out.push((30940, |cx| {
        item_tag(
            cx,
            |id| id == "minecraft:goat_horn",
            |tag| {
                let variant = number_int(get(tag, "SoundVariant"), 0);
                let sound = GOAT_HORN_INSTRUMENTS[if (0..8).contains(&variant) {
                    variant as usize
                } else {
                    0
                }];
                remove(tag, "SoundVariant");
                set(tag, "instrument", string(sound));
            },
        );
    }));
    out.push((30970, |cx| {
        let input = cx.input();
        cx.each(Ty::ItemStack, |stack| {
            let book = matches!(
                text(get(stack, "id")),
                Some("minecraft:writable_book" | "minecraft:written_book")
            );
            if book && let Some(tag) = get_mut(stack, "tag") {
                remove(tag, "filtered_title");
                remove(tag, "filtered_pages");
                reread(input, Ty::ItemStack, stack);
            }
        });
    }));
    out.push((30970, |cx| {
        let output = cx.output();
        cx.block_entity("minecraft:sign", |sign| {
            for line in 1..=4 {
                remove(sign, &format!("FilteredText{line}"));
            }
            reread(output, Ty::BlockEntity, sign);
        });
    }));
    out.push((30970, |cx| {
        cx.entity("minecraft:cat", |cat| {
            if text(get(cat, "variant")) == Some("minecraft:british") {
                set(cat, "variant", string("minecraft:british_shorthair"));
            }
        });
    }));
    out.push((30970, |cx| {
        rename_criteria(cx, "minecraft:husbandry/complete_catalogue", |key| {
            (key == "minecraft:british").then(|| "minecraft:british_shorthair".to_owned())
        })
    }));
    out.push((30970, |cx| {
        cx.each(Ty::PoiChunk, |chunk| {
            let Some(Tag::Compound(sections)) = get_mut(chunk, "Sections") else { return };
            for section in sections.values_mut() {
                update(section, "Records", |records| match stream(&records) {
                    Some(items) => Tag::List(items.into_iter().filter(|record| matches!(text(get(record, "type")), Some(kind) if kind != "minecraft:unemployed" && kind != "minecraft:nitwit")).collect()),
                    None => records,
                });
            }
        });
    }));
    out.push((31080, |cx| {
        cx.each_out(Ty::Chunk, |chunk| {
            let dimension =
                get(chunk, "__context").and_then(|context| text(get(context, "dimension")));
            if dimension != Some("minecraft:overworld") {
                remove(chunk, "blending_data");
            }
        });
    }));
    out.push((32090, |cx| {
        let input = cx.input();
        cx.items("minecraft:pig_spawn_egg", |stack| {
            let entity = get(stack, "tag")
                .and_then(|tag| get(tag, "EntityTag"))
                .filter(|entity| typed(input, Ty::EntityTree, entity));
            if let Some(id) = entity.and_then(|entity| text(get(entity, "id"))) {
                let egg =
                    lookup(SPAWN_EGGS, id).unwrap_or_else(|| "minecraft:pig_spawn_egg".to_owned());
                set(stack, "id", Tag::String(egg));
            }
        });
    }));
    out.push((33220, |cx| {
        cx.each(Ty::Entity, effect_durations);
        cx.each(Ty::Player, effect_durations);
        item_tag(
            cx,
            |id| POTION_ITEMS.contains(&id),
            |tag| update(tag, "CustomPotionEffects", effect_list_durations),
        );
    }));
    out.push((34380, |cx| {
        cx.each(Ty::BlockEntity, |block_entity| {
            if has_id(block_entity, "minecraft:suspicious_sand") {
                set(block_entity, "id", string("minecraft:brushable_block"));
            }
        });
    }));
    out.push((34380, |cx| {
        cx.each_out(Ty::BlockEntity, |block_entity| {
            if has_id(block_entity, "minecraft:brushable_block") {
                rename_field(block_entity, "loot_table", "LootTable");
                rename_field(block_entity, "loot_table_seed", "LootTableSeed");
            }
        });
    }));
    out.push((34380, |cx| {
        cx.each_out(Ty::ItemName, |name| {
            if let Tag::String(id) = name
                && let Some(new) = lookup(&POTTERY_SHARD_RENAMES, id)
            {
                *id = new;
            }
        });
    }));
    out.push((34390, |cx| double_sided_sign(cx, "minecraft:sign")));
    out.push((34391, |cx| double_sided_sign(cx, "minecraft:hanging_sign")));
    out.push((34400, |cx| {
        cx.rename(Ty::MultiNoiseBiomeSourceParameterList, |id| {
            (id == "minecraft:overworld_update_1_20").then_some("minecraft:overworld")
        })
    }));
    out.push((34400, |cx| {
        remove_feature_flags(cx, &["minecraft:update_1_20"])
    }));
    out.push((34470, |cx| {
        rename_items(cx, |id| {
            POTTERY_SHARDS
                .contains(&id)
                .then(|| id.replace("_pottery_shard", "_pottery_sherd"))
        })
    }));
    out.push((34480, |cx| {
        let input = cx.input();
        cx.block_entity("minecraft:decorated_pot", |pot| {
            if get(pot, "shards").is_some_and(|shards| {
                typed_field(
                    input,
                    Registry::BlockEntities,
                    "minecraft:decorated_pot",
                    "shards",
                    shards,
                )
            }) {
                rename_field(pot, "shards", "sherds");
                restore(pot, "shards");
            }
        });
    }));
    out.push((34500, |cx| {
        cx.each(Ty::Chunk, |chunk| {
            update(chunk, "Status", chunk_status);
            if let Some(retrogen) = get_mut(chunk, "below_zero_retrogen") {
                update(retrogen, "target_status", chunk_status);
            }
        });
    }));
    out.push((34510, |cx| {
        cx.each(Ty::Chunk, |chunk| {
            remove(chunk, "isLightOn");
            delete_section_light(chunk);
        });
    }));
    out.push((34590, |cx| {
        cx.each(Ty::Level, |level| {
            if get(level, "DragonFight").is_some() {
                return;
            }
            let mut fight = get(level, "DimensionData")
                .and_then(|data| get(data, "1"))
                .and_then(|end| get(end, "DragonFight"))
                .cloned()
                .unwrap_or_else(|| Tag::Compound(Compound::new()));
            update(&mut fight, "ExitPortalLocation", block_pos);
            set(level, "DragonFight", fight);
        });
    }));
}

fn lookup(pairs: &[(&str, &str)], key: &str) -> Option<String> {
    pairs
        .iter()
        .find(|(old, _)| *old == key)
        .map(|(_, new)| (*new).to_owned())
}

fn delete_section_light(chunk: &mut Tag) {
    if let Some(Tag::List(sections)) = get_mut(chunk, "sections") {
        for section in sections {
            remove(section, "BlockLight");
            remove(section, "SkyLight");
        }
    }
}

fn entity_variant(
    cx: &mut Cx,
    id: &str,
    field: &'static str,
    names: fn(i32) -> Option<&'static str>,
) {
    cx.entity(id, |entity| {
        let Some(value) = get(entity, field).cloned() else {
            return;
        };
        let variant = match &value {
            number if crate::tag::is_number(number) => {
                names(number_int(Some(number), 0)).map_or(value.clone(), string)
            }
            _ => value,
        };
        set(entity, "variant", variant);
    });
}

fn rename_criteria(cx: &mut Cx, advancement: &'static str, rename: fn(&str) -> Option<String>) {
    cx.each(Ty::Advancements, |advancements| {
        if let Some(entry) = get_mut(advancements, advancement)
            && let Some(Tag::Compound(criteria)) = get_mut(entry, "criteria")
        {
            let old = std::mem::take(criteria);
            *criteria = old
                .into_iter()
                .map(|(key, value)| (rename(&key).unwrap_or(key), value))
                .collect();
        }
    });
}

fn item_tag(cx: &mut Cx, filter: fn(&str) -> bool, mut fix: impl FnMut(&mut Tag)) {
    cx.each(Ty::ItemStack, |stack| {
        if text(get(stack, "id")).is_some_and(filter)
            && let Some(tag) = get_mut(stack, "tag")
        {
            fix(tag);
        }
    });
}

fn effect_durations(entity: &mut Tag) {
    for field in ["Effects", "ActiveEffects", "CustomPotionEffects"] {
        update(entity, field, effect_list_durations);
    }
}

fn effect_list_durations(effects: Tag) -> Tag {
    Tag::List(
        list_of(Some(&effects))
            .into_iter()
            .map(|mut effect| {
                let duration = number_int(get(&effect, "Duration"), -1);
                update(&mut effect, "FactorCalculationData", |mut data| {
                    let timestamp = number_int(get(&data, "effect_changed_timestamp"), -1);
                    remove(&mut data, "effect_changed_timestamp");
                    set(
                        &mut data,
                        "ticks_active",
                        Tag::Int(timestamp.wrapping_sub(duration)),
                    );
                    data
                });
                effect
            })
            .collect(),
    )
}

fn double_sided_sign(cx: &mut Cx, id: &str) {
    let output = cx.output();
    cx.block_entity(id, |sign| {
        let lines: Vec<Tag> = (1..=4)
            .map(|line| {
                get(sign, &format!("Text{line}"))
                    .cloned()
                    .unwrap_or_else(empty_component)
            })
            .collect();
        let filtered: Vec<Option<Tag>> = (1..=4)
            .map(|line| get(sign, &format!("FilteredText{line}")).cloned())
            .collect();
        let mut front = compound([
            ("messages", Tag::List(lines.clone())),
            (
                "color",
                get(sign, "Color")
                    .cloned()
                    .unwrap_or_else(|| string("black")),
            ),
            (
                "has_glowing_text",
                get(sign, "GlowingText")
                    .cloned()
                    .unwrap_or_else(|| boolean(false)),
            ),
        ]);
        if filtered.iter().any(Option::is_some) {
            let messages = filtered
                .into_iter()
                .zip(&lines)
                .map(|(line, fallback)| line.unwrap_or_else(|| fallback.clone()))
                .collect();
            set(&mut front, "filtered_messages", Tag::List(messages));
        }
        set(sign, "front_text", front);
        let back = compound([
            ("messages", Tag::List(vec![empty_component(); 4])),
            ("color", string("black")),
            ("has_glowing_text", boolean(false)),
        ]);
        set(sign, "back_text", back);
        set(sign, "is_waxed", boolean(false));
        set(sign, "_filtered_correct", boolean(true));
        for field in SIGN_FIELDS_TO_DROP {
            remove(sign, field);
        }
        reread(output, Ty::BlockEntity, sign);
    });
}

fn chunk_status(status: Tag) -> Tag {
    match text(Some(&status)) {
        Some(id) => {
            let id = namespaced(id);
            string(match id.as_str() {
                "minecraft:liquid_carvers" => "minecraft:carvers",
                "minecraft:heightmaps" => "minecraft:spawn",
                other => other,
            })
        }
        None => status,
    }
}

pub fn empty_component() -> Tag {
    string(r#"{"text":""}"#)
}
