use calcite_nbt::{Compound, Tag};

use crate::fix::{Cx, FixFn, has_id};
use crate::fixes::shared::{rename_blocks, rename_items, renamer};
use crate::fixes::v3077_3459::{POTION_ITEMS, SIGN_FIELDS_TO_DROP, empty_component};
use crate::id::namespaced;
use crate::layout::{Registry, Schema, Shape, Ty};
use crate::raw::restore;
use crate::read::{reads, reread};
use crate::tables::{MOB_EFFECT_IDS, SCOREBOARD_DISPLAY_SLOTS};
use crate::tag::{
    as_double, compound, fix_string_field, get, get_mut, is_number, list_of, number_bool,
    number_float, number_int, remove, rename_and_fix, rename_field, set, stream, string, text,
    update,
};

const CHESTED_HORSES: [&str; 4] = [
    "minecraft:llama",
    "minecraft:trader_llama",
    "minecraft:mule",
    "minecraft:donkey",
];

const PATROLLING_MOBS: [&str; 6] = [
    "minecraft:witch",
    "minecraft:ravager",
    "minecraft:pillager",
    "minecraft:illusioner",
    "minecraft:evoker",
    "minecraft:vindicator",
];

pub fn register(out: &mut Vec<(u32, FixFn)>) {
    out.push((35640, |cx| drop_invalid_sign_data(cx, "minecraft:sign")));
    out.push((35641, |cx| {
        drop_invalid_sign_data(cx, "minecraft:hanging_sign")
    }));
    out.push((35650, |cx| {
        cx.each(Ty::SavedRandomSequences, |saved| {
            update(saved, "data", |data| compound([("sequences", data)]))
        })
    }));
    out.push((35660, scoreboard_display_slots));
    out.push((35680, mob_effect_ids));
    out.push((36830, |cx| {
        let output = cx.output();
        cx.entity("minecraft:tnt", |tnt| {
            set(
                tnt,
                "block_state",
                compound([("Name", string("minecraft:tnt"))]),
            );
            if let Some(fuse) = get(tnt, "Fuse").cloned() {
                set(tnt, "fuse", fuse);
            }
            reread(output, Ty::Entity, tnt);
        });
    }));
    out.push((36850, projectile_stored_item));
    out.push((36920, |cx| {
        rename_blocks(cx, renamer(&[("minecraft:grass", "minecraft:short_grass")]))
    }));
    out.push((36920, |cx| {
        rename_items(cx, renamer(&[("minecraft:grass", "minecraft:short_grass")]))
    }));
    out.push((38000, |cx| {
        rename_items(
            cx,
            renamer(&[("minecraft:scute", "minecraft:turtle_scute")]),
        )
    }));
    out.push((38030, |cx| {
        cx.each(Ty::ItemStack, |stack| {
            let Some(tag) = get_mut(stack, "tag") else {
                return;
            };
            for field in ["Enchantments", "StoredEnchantments"] {
                update_list(tag, field, |mut enchantment| {
                    fix_string_field(&mut enchantment, "id", |id| {
                        if namespaced(id) == "minecraft:sweeping" {
                            "minecraft:sweeping_edge".to_owned()
                        } else {
                            id.to_owned()
                        }
                    });
                    enchantment
                });
            }
        });
    }));
    out.push((38071, |cx| {
        cx.each(Ty::SavedMapData, |saved| {
            if let Some(data) = get_mut(saved, "data")
                && let Some(Tag::List(banners)) = get_mut(data, "banners")
            {
                banners
                    .iter_mut()
                    .for_each(|banner| update(banner, "Pos", block_pos));
            }
        });
    }));
    out.push((38080, |cx| {
        horse_body_armor(cx, "minecraft:horse", "ArmorItem", true)
    }));
    out.push((38081, |cx| {
        horse_body_armor(cx, "minecraft:llama", "DecorItem", false)
    }));
    out.push((38082, |cx| {
        horse_body_armor(cx, "minecraft:trader_llama", "DecorItem", false)
    }));
    out.push((38090, chested_horse_slots));
    out.push((38120, |cx| cx.entity("minecraft:wolf", wolf_health)));
    out.push((38130, block_pos_format));
    out.push((38140, jump_strength));
}

pub fn typed_field(schema: &Schema, registry: Registry, id: &str, name: &str, value: &Tag) -> bool {
    schema
        .option(registry, id)
        .is_some_and(|shape| field_reads(schema, shape, name, value))
}

fn field_reads(schema: &Schema, shape: &Shape, name: &str, value: &Tag) -> bool {
    field_shape(shape, name).is_some_and(|field| reads(schema, field, value))
}

fn field_shape<'a>(shape: &'a Shape, name: &str) -> Option<&'a Shape> {
    match shape {
        Shape::Fields(fields) => fields
            .iter()
            .find(|field| field.name == name)
            .map(|field| &*field.shape),
        Shape::And(parts) => parts.iter().find_map(|part| field_shape(part, name)),
        Shape::Hook(_, inner) => field_shape(inner, name),
        _ => None,
    }
}

pub fn block_pos(pos: Tag) -> Tag {
    let coordinate = |key: &str| {
        get(&pos, key)
            .filter(|value| is_number(value))
            .map(|value| number_int(Some(value), 0))
    };
    let coordinates = (coordinate("X"), coordinate("Y"), coordinate("Z"));
    match coordinates {
        (Some(x), Some(y), Some(z)) => Tag::IntArray(vec![x, y, z]),
        _ => pos,
    }
}

fn update_list(tag: &mut Tag, key: &str, fix: impl FnMut(Tag) -> Tag) {
    update(tag, key, |list| match stream(&list) {
        Some(items) => Tag::List(items.into_iter().map(fix).collect()),
        None => list,
    });
}

fn drop_invalid_sign_data(cx: &mut Cx, id: &str) {
    let input = cx.input();
    cx.block_entity(id, |sign| {
        if number_bool(get(sign, "_filtered_correct"), false) {
            remove(sign, "_filtered_correct");
            return;
        }
        update(sign, "front_text", sign_text);
        update(sign, "back_text", sign_text);
        for field in SIGN_FIELDS_TO_DROP {
            remove(sign, field);
        }
        reread(input, Ty::BlockEntity, sign);
    });
}

fn sign_text(mut side: Tag) -> Tag {
    let Some(filtered) = get(&side, "filtered_messages").and_then(stream) else {
        return side;
    };
    let empty = empty_component();
    let lines = get(&side, "messages").and_then(stream).unwrap_or_default();
    let fixed: Vec<Tag> = filtered
        .into_iter()
        .enumerate()
        .map(|(index, line)| {
            if line == empty {
                lines.get(index).cloned().unwrap_or_else(|| empty.clone())
            } else {
                line
            }
        })
        .collect();
    if fixed == lines {
        remove(&mut side, "filtered_messages");
    } else {
        set(&mut side, "filtered_messages", Tag::List(fixed));
    }
    side
}

fn scoreboard_display_slots(cx: &mut Cx) {
    let input = cx.input();
    cx.each(Ty::SavedScoreboard, |saved| {
        if !get(saved, "data")
            .is_some_and(|data| field_reads(input, input.ty(Ty::SavedScoreboard), "data", data))
        {
            return;
        }
        if let Some(data) = get_mut(saved, "data")
            && let Some(Tag::Compound(slots)) = get_mut(data, "DisplaySlots")
        {
            let old = std::mem::take(slots);
            *slots = old
                .into_iter()
                .map(|(slot, value)| {
                    match SCOREBOARD_DISPLAY_SLOTS
                        .iter()
                        .find(|(old, _)| *old == slot)
                    {
                        Some((_, new)) => ((*new).to_owned(), value),
                        None => (slot, value),
                    }
                })
                .collect();
        }
    });
}

fn mob_effect_ids(cx: &mut Cx) {
    cx.block_entity("minecraft:beacon", |beacon| {
        effect_id_field(beacon, "Primary", "primary_effect");
        effect_id_field(beacon, "Secondary", "secondary_effect");
    });
    cx.each(Ty::Entity, |entity| {
        if has_id(entity, "minecraft:mooshroom") {
            let empty = Tag::Compound(Compound::new());
            let entry = stew_entry(entity, empty.clone());
            if entry != empty {
                set(entity, "stew_effects", Tag::List(vec![entry]));
            }
            remove(entity, "EffectId");
            remove(entity, "EffectDuration");
        }
        if has_id(entity, "minecraft:arrow") {
            effect_list(entity, "CustomPotionEffects", "custom_potion_effects");
        }
        if has_id(entity, "minecraft:area_effect_cloud") {
            effect_list(entity, "Effects", "effects");
        }
        effect_list(entity, "ActiveEffects", "active_effects");
    });
    cx.each(Ty::Player, |player| {
        effect_list(player, "ActiveEffects", "active_effects")
    });
    cx.each(Ty::ItemStack, |stack| {
        let id = text(get(stack, "id")).unwrap_or("").to_owned();
        let Some(tag) = get_mut(stack, "tag") else {
            return;
        };
        if id == "minecraft:suspicious_stew" {
            let effects = get(tag, "Effects").and_then(stream).map(|effects| {
                Tag::List(
                    effects
                        .into_iter()
                        .map(|effect| stew_entry(&effect.clone(), effect))
                        .collect(),
                )
            });
            replace_field(tag, "Effects", "effects", effects);
        } else if POTION_ITEMS.contains(&id.as_str()) {
            effect_list(tag, "CustomPotionEffects", "custom_potion_effects");
        }
    });
}

fn effect_id(tag: &Tag, field: &str) -> Option<Tag> {
    let id = number_int(Some(get(tag, field).filter(|value| is_number(value))?), 0);
    MOB_EFFECT_IDS
        .iter()
        .find(|(known, _)| *known == id)
        .map(|(_, name)| string(name))
}

fn replace_field(tag: &mut Tag, old: &str, new: &str, value: Option<Tag>) {
    remove(tag, old);
    if let Some(value) = value {
        set(tag, new, value);
    }
}

fn effect_id_field(tag: &mut Tag, old: &str, new: &str) {
    let id = effect_id(tag, old);
    replace_field(tag, old, new, id);
}

fn effect_instance(mut effect: Tag) -> Tag {
    effect_id_field(&mut effect, "Id", "id");
    for (old, new) in [
        ("Ambient", "ambient"),
        ("Amplifier", "amplifier"),
        ("Duration", "duration"),
        ("ShowParticles", "show_particles"),
        ("ShowIcon", "show_icon"),
    ] {
        rename_field(&mut effect, old, new);
    }
    let hidden = get(&effect, "HiddenEffect").cloned().map(effect_instance);
    replace_field(&mut effect, "HiddenEffect", "hidden_effect", hidden);
    effect
}

fn effect_list(tag: &mut Tag, old: &str, new: &str) {
    let effects = get(tag, old)
        .and_then(stream)
        .map(|effects| Tag::List(effects.into_iter().map(effect_instance).collect()));
    replace_field(tag, old, new, effects);
}

fn stew_entry(input: &Tag, mut output: Tag) -> Tag {
    let id = effect_id(input, "EffectId");
    replace_field(&mut output, "EffectId", "id", id);
    let duration = get(input, "EffectDuration").cloned();
    replace_field(&mut output, "EffectDuration", "duration", duration);
    output
}

fn projectile_stored_item(cx: &mut Cx) {
    let input = cx.input();
    let output = cx.output();
    cx.each(Ty::Entity, |entity| {
        let item = if has_id(entity, "minecraft:trident") {
            if get(entity, "Trident").is_some_and(|trident| {
                typed_field(
                    input,
                    Registry::Entities,
                    "minecraft:trident",
                    "Trident",
                    trident,
                )
            }) {
                rename_field(entity, "Trident", "item");
                restore(entity, "Trident");
            }
            return;
        } else if has_id(entity, "minecraft:arrow") {
            if text(get(entity, "Potion")).unwrap_or("minecraft:empty") == "minecraft:empty" {
                "minecraft:arrow"
            } else {
                "minecraft:tipped_arrow"
            }
        } else if has_id(entity, "minecraft:spectral_arrow") {
            "minecraft:spectral_arrow"
        } else {
            return;
        };
        set(
            entity,
            "item",
            compound([("id", string(item)), ("Count", Tag::Int(1))]),
        );
        reread(output, Ty::Entity, entity);
    });
}

fn horse_body_armor(cx: &mut Cx, id: &str, field: &'static str, clear_armor_items: bool) {
    let output = cx.output();
    cx.entity(id, |horse| {
        if let Some(armor) = remove(horse, field) {
            if clear_armor_items {
                update_list(
                    horse,
                    "ArmorItems",
                    indexed(|index, item| {
                        if index == 2 {
                            Tag::Compound(Compound::new())
                        } else {
                            item
                        }
                    }),
                );
                update(horse, "ArmorDropChances", |chances| {
                    Tag::List(
                        list_of(Some(&chances))
                            .into_iter()
                            .enumerate()
                            .map(|(index, chance)| {
                                if index == 2 {
                                    Tag::Float(0.085)
                                } else {
                                    chance
                                }
                            })
                            .collect(),
                    )
                });
            }
            set(horse, "body_armor_item", armor);
            set(horse, "body_armor_drop_chance", Tag::Float(2.0));
        }
        reread(output, Ty::Entity, horse);
    });
}

fn indexed(mut fix: impl FnMut(usize, Tag) -> Tag) -> impl FnMut(Tag) -> Tag {
    let mut index = 0;
    move |item| {
        let fixed = fix(index, item);
        index += 1;
        fixed
    }
}

fn chested_horse_slots(cx: &mut Cx) {
    let input = cx.input();
    cx.each(Ty::Entity, |entity| {
        let Some(&id) = CHESTED_HORSES.iter().find(|id| has_id(entity, id)) else {
            return;
        };
        if !get(entity, "Items")
            .is_some_and(|items| typed_field(input, Registry::Entities, id, "Items", items))
        {
            return;
        }
        if let Some(Tag::List(items)) = get_mut(entity, "Items") {
            for item in items {
                update(item, "Slot", |slot| {
                    Tag::Byte(number_int(Some(&slot), 2).wrapping_sub(2) as i8)
                });
            }
        }
    });
}

fn wolf_health(wolf: &mut Tag) {
    let mut adjusted = false;
    update(wolf, "Attributes", |attributes| {
        let fixed = list_of(Some(&attributes))
            .into_iter()
            .map(|mut attribute| {
                if namespaced(text(get(&attribute, "Name")).unwrap_or(""))
                    == "minecraft:generic.max_health"
                {
                    update(&mut attribute, "Base", |base| {
                        if as_double(Some(&base), 0.0) == 20.0 {
                            adjusted = true;
                            Tag::Double(40.0)
                        } else {
                            base
                        }
                    });
                }
                attribute
            })
            .collect();
        Tag::List(fixed)
    });
    if adjusted {
        update(wolf, "Health", |health| {
            Tag::Float(number_float(Some(&health), 0.0) * 2.0)
        });
    }
}

fn block_pos_fields(record: &mut Tag, fields: &[(&str, &str)]) {
    for (old, new) in fields {
        rename_and_fix(record, old, new, block_pos);
    }
}

fn block_pos_format(cx: &mut Cx) {
    cx.each(Ty::Entity, |entity| {
        let fields: &[(&str, &str)] = if has_id(entity, "minecraft:bee") {
            &[("HivePos", "hive_pos"), ("FlowerPos", "flower_pos")]
        } else if has_id(entity, "minecraft:end_crystal") {
            &[("BeamTarget", "beam_target")]
        } else if has_id(entity, "minecraft:wandering_trader") {
            &[("WanderTarget", "wander_target")]
        } else if PATROLLING_MOBS.iter().any(|id| has_id(entity, id)) {
            &[("PatrolTarget", "patrol_target")]
        } else {
            &[]
        };
        block_pos_fields(entity, fields);
        block_pos_fields(entity, &[("Leash", "leash")]);
    });
    cx.block_entity("minecraft:beehive", |hive| {
        block_pos_fields(hive, &[("FlowerPos", "flower_pos")])
    });
    cx.block_entity("minecraft:end_gateway", |gateway| {
        block_pos_fields(gateway, &[("ExitPortal", "exit_portal")])
    });
    let output = cx.output();
    cx.each(Ty::SavedMapData, |saved| {
        if let Some(data) = get_mut(saved, "data") {
            update(data, "frames", |frames| {
                let fixed = list_of(Some(&frames))
                    .into_iter()
                    .map(|mut frame| {
                        rename_and_fix(&mut frame, "Pos", "pos", block_pos);
                        rename_field(&mut frame, "Rotation", "rotation");
                        rename_field(&mut frame, "EntityId", "entity_id");
                        frame
                    })
                    .collect();
                Tag::List(fixed)
            });
            update(data, "banners", |banners| {
                let fixed = list_of(Some(&banners))
                    .into_iter()
                    .map(|mut banner| {
                        rename_field(&mut banner, "Pos", "pos");
                        rename_field(&mut banner, "Color", "color");
                        rename_field(&mut banner, "Name", "name");
                        banner
                    })
                    .collect();
                Tag::List(fixed)
            });
        }
        reread(output, Ty::SavedMapData, saved);
    });
    cx.items("minecraft:compass", |compass| {
        if let Some(tag) = get_mut(compass, "tag") {
            update(tag, "LodestonePos", block_pos);
        }
    });
}

fn jump_strength_name(name: Tag) -> Tag {
    match text(Some(&name)) {
        Some(id) if namespaced(id) == "minecraft:horse.jump_strength" => {
            string("minecraft:generic.jump_strength")
        }
        _ => name,
    }
}

fn jump_strength(cx: &mut Cx) {
    cx.each(Ty::ItemStack, |stack| {
        if let Some(tag) = get_mut(stack, "tag") {
            update_list(tag, "AttributeModifiers", |mut modifier| {
                update(&mut modifier, "AttributeName", jump_strength_name);
                modifier
            });
        }
    });
    for ty in [Ty::Entity, Ty::Player] {
        cx.each(ty, |entity| {
            update_list(entity, "Attributes", |mut attribute| {
                update(&mut attribute, "Name", jump_strength_name);
                attribute
            });
        });
    }
}
