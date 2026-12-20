use calcite_java::uuid::uuid_from_string;
use calcite_nbt::{Compound, Tag};

use crate::fix::{FixFn, has_id};
use crate::fixes::shared::{
    namespaced_renamer, rename_advancements, rename_blocks, rename_entity, rename_items,
};
use crate::id::namespaced;
use crate::layout::Ty;
use crate::raw::restore;
use crate::read::typed;
use crate::tables::{
    UUID_ABSTRACT_HORSES, UUID_ANIMALS, UUID_LIVING_ENTITIES, UUID_MOBS, UUID_PROJECTILES,
    UUID_TAMEABLE_ANIMALS, WALL_BLOCKS,
};
use crate::tag::{
    compound, get, get_mut, list_of, number_int, number_long, remove, set, text, update,
};

const FUNGUS: &[(&str, &str)] = &[
    ("minecraft:warped_fungi", "minecraft:warped_fungus"),
    ("minecraft:crimson_fungi", "minecraft:crimson_fungus"),
];
const THROWABLES: [&str; 5] = [
    "minecraft:egg",
    "minecraft:ender_pearl",
    "minecraft:experience_bottle",
    "minecraft:snowball",
    "minecraft:potion",
];
const ARROWS: [&str; 3] = [
    "minecraft:arrow",
    "minecraft:spectral_arrow",
    "minecraft:trident",
];

pub fn register(out: &mut Vec<(u32, FixFn)>) {
    out.push((25010, |cx| {
        for id in [
            "minecraft:furnace",
            "minecraft:blast_furnace",
            "minecraft:smoker",
        ] {
            cx.block_entity(id, furnace_recipes);
        }
    }));
    out.push((25030, |cx| {
        cx.each(Ty::BlockState, |state| {
            if text(get(state, "Name")).is_some_and(|name| WALL_BLOCKS.contains(&name))
                && let Some(properties) = get_mut(state, "Properties")
            {
                for side in ["east", "west", "north", "south"] {
                    if let Some(Tag::String(value)) = get_mut(properties, side) {
                        *value = if value == "true" { "low" } else { "none" }.to_owned();
                    }
                }
            }
        });
    }));
    out.push((25030, |cx| {
        rename_advancements(cx, |id| {
            (namespaced(id) == "minecraft:recipes/misc/composter")
                .then(|| "minecraft:recipes/decorations/composter".to_owned())
        });
    }));
    out.push((25050, |cx| {
        cx.entity("minecraft:villager", |villager| {
            if let Some(brain) = get_mut(villager, "Brain")
                && let Some(Tag::Compound(memories)) = get_mut(brain, "memories")
            {
                for memory in memories.values_mut() {
                    let value = std::mem::replace(memory, Tag::Byte(0));
                    *memory = compound([("value", value)]);
                }
            }
        });
    }));
    out.push((25080, |cx| rename_items(cx, namespaced_renamer(FUNGUS))));
    out.push((25080, |cx| rename_blocks(cx, namespaced_renamer(FUNGUS))));
    out.push((25090, |cx| {
        rename_entity(cx, "minecraft:zombie_pigman", "minecraft:zombified_piglin")
    }));
    out.push((25090, |cx| {
        rename_items(
            cx,
            namespaced_renamer(&[(
                "minecraft:zombie_pigman_spawn_egg",
                "minecraft:zombified_piglin_spawn_egg",
            )]),
        )
    }));
    out.push((25110, |cx| cx.each(Ty::Entity, projectile_owner)));
    out.push((25111, |cx| {
        let input = cx.input();
        cx.entity("minecraft:potion", |potion| {
            if get(potion, "Potion").is_some_and(|item| typed(input, Ty::ItemStack, item))
                && let Some(item) = remove(potion, "Potion")
            {
                set(potion, "Item", item);
                restore(potion, "Potion");
            }
        });
    }));
    out.push((25140, |cx| cx.each(Ty::Entity, entity_uuids)));
    out.push((25140, |cx| {
        cx.block_entity("minecraft:conduit", |conduit| {
            replace_ml(conduit, "target_uuid", "Target")
        });
        cx.block_entity("minecraft:skull", skull_owner);
    }));
    out.push((25140, |cx| {
        cx.each(Ty::Player, |player| {
            if let Some(vehicle) = get_mut(player, "RootVehicle") {
                replace_least_most(vehicle, "Attach", "Attach");
            }
            living_entity_uuids(player);
            replace_least_most(player, "UUID", "UUID");
        });
    }));
    out.push((25140, |cx| cx.each(Ty::Level, level_uuids)));
    out.push((25140, |cx| {
        cx.each(Ty::SavedRaids, |saved| {
            let Some(data) = get_mut(saved, "data") else {
                return;
            };
            update(data, "Raids", |raids| {
                Tag::List(
                    list_of(Some(&raids))
                        .into_iter()
                        .map(|mut raid| {
                            update(&mut raid, "HeroesOfTheVillage", |heroes| {
                                Tag::List(
                                    list_of(Some(&heroes))
                                        .into_iter()
                                        .map(|hero| {
                                            uuid_from_longs(&hero, "UUIDMost", "UUIDLeast")
                                                .unwrap_or(hero)
                                        })
                                        .collect(),
                                )
                            });
                            raid
                        })
                        .collect(),
                )
            });
        });
    }));
    out.push((25140, |cx| {
        cx.each(Ty::ItemStack, |stack| {
            let head = text(get(stack, "id")) == Some("minecraft:player_head");
            let Some(tag) = get_mut(stack, "tag") else {
                return;
            };
            update(tag, "AttributeModifiers", |modifiers| {
                Tag::List(
                    list_of(Some(&modifiers))
                        .into_iter()
                        .map(|mut modifier| {
                            replace_least_most(&mut modifier, "UUID", "UUID");
                            modifier
                        })
                        .collect(),
                )
            });
            if head && let Some(owner) = get_mut(tag, "SkullOwner") {
                replace_string(owner, "Id", "Id");
            }
        });
    }));
}

fn furnace_recipes(furnace: &mut Tag) {
    let size = number_int(get(furnace, "RecipesUsedSize"), 0);
    remove(furnace, "RecipesUsedSize");
    let mut used = Compound::new();
    for index in 0..size.max(0) {
        let location_key = format!("RecipeLocation{index}");
        let amount_key = format!("RecipeAmount{index}");
        let amount = number_int(get(furnace, &amount_key), 0);
        if amount > 0
            && let Some(Tag::String(location)) = get(furnace, &location_key)
        {
            used.insert(namespaced(location), Tag::Int(amount));
        }
        remove(furnace, &location_key);
        remove(furnace, &amount_key);
    }
    set(furnace, "RecipesUsed", Tag::Compound(used));
}

fn projectile_owner(entity: &mut Tag) {
    let (most, least) = if THROWABLES.iter().any(|id| has_id(entity, id)) {
        let owner = get(entity, "owner");
        let bits = (
            number_long(owner.and_then(|owner| get(owner, "M")), 0),
            number_long(owner.and_then(|owner| get(owner, "L")), 0),
        );
        remove(entity, "owner");
        bits
    } else if has_id(entity, "minecraft:llama_spit") {
        let owner = get(entity, "Owner");
        let bits = (
            number_long(owner.and_then(|owner| get(owner, "OwnerUUIDMost")), 0),
            number_long(owner.and_then(|owner| get(owner, "OwnerUUIDLeast")), 0),
        );
        remove(entity, "Owner");
        bits
    } else if ARROWS.iter().any(|id| has_id(entity, id)) {
        let bits = (
            number_long(get(entity, "OwnerUUIDMost"), 0),
            number_long(get(entity, "OwnerUUIDLeast"), 0),
        );
        remove(entity, "OwnerUUIDMost");
        remove(entity, "OwnerUUIDLeast");
        bits
    } else {
        return;
    };
    if most != 0 && least != 0 {
        set(entity, "OwnerUUID", uuid_tag(most, least));
    }
}

fn uuid_tag(most: i64, least: i64) -> Tag {
    Tag::IntArray(vec![
        (most >> 32) as i32,
        most as i32,
        (least >> 32) as i32,
        least as i32,
    ])
}

fn uuid_from_longs(tag: &Tag, most: &str, least: &str) -> Option<Tag> {
    let most = number_long(get(tag, most), 0);
    let least = number_long(get(tag, least), 0);
    (most != 0 && least != 0).then(|| uuid_tag(most, least))
}

fn uuid_from_field(tag: &Tag, key: &str) -> Option<Tag> {
    let uuid = uuid_from_string(text(get(tag, key))?)?;
    Some(uuid_tag((uuid >> 64) as i64, uuid as i64))
}

fn replace_string(tag: &mut Tag, old: &str, new: &str) {
    if let Some(uuid) = uuid_from_field(tag, old) {
        remove(tag, old);
        set(tag, new, uuid);
    }
}

fn replace_ml(tag: &mut Tag, old: &str, new: &str) {
    if let Some(uuid) = get(tag, old).and_then(|value| uuid_from_longs(value, "M", "L")) {
        remove(tag, old);
        set(tag, new, uuid);
    }
}

fn replace_least_most(tag: &mut Tag, old: &str, new: &str) {
    let most = format!("{old}Most");
    let least = format!("{old}Least");
    if let Some(uuid) = uuid_from_longs(tag, &most, &least) {
        remove(tag, &most);
        remove(tag, &least);
        set(tag, new, uuid);
    }
}

fn living_entity_uuids(entity: &mut Tag) {
    update(entity, "Attributes", |attributes| {
        Tag::List(
            list_of(Some(&attributes))
                .into_iter()
                .map(|mut attribute| {
                    update(&mut attribute, "Modifiers", |modifiers| {
                        Tag::List(
                            list_of(Some(&modifiers))
                                .into_iter()
                                .map(|mut modifier| {
                                    replace_least_most(&mut modifier, "UUID", "UUID");
                                    modifier
                                })
                                .collect(),
                        )
                    });
                    attribute
                })
                .collect(),
        )
    });
}

fn mob_uuids(entity: &mut Tag) {
    living_entity_uuids(entity);
    if let Some(leash) = get_mut(entity, "Leash") {
        replace_least_most(leash, "UUID", "UUID");
    }
}

fn animal_uuids(entity: &mut Tag) {
    mob_uuids(entity);
    replace_least_most(entity, "LoveCause", "LoveCause");
}

fn entity_uuids(entity: &mut Tag) {
    replace_least_most(entity, "UUID", "UUID");
    let is = |ids: &[&str], entity: &Tag| ids.iter().any(|id| has_id(entity, id));
    if is(UUID_ABSTRACT_HORSES, entity) || is(UUID_TAMEABLE_ANIMALS, entity) {
        animal_uuids(entity);
        replace_string(entity, "OwnerUUID", "Owner");
    }
    if is(UUID_ANIMALS, entity) {
        animal_uuids(entity);
    }
    if is(UUID_MOBS, entity) {
        mob_uuids(entity);
    }
    if is(UUID_LIVING_ENTITIES, entity) {
        living_entity_uuids(entity);
    }
    if is(UUID_PROJECTILES, entity)
        && let Some(owner) = remove(entity, "OwnerUUID")
    {
        set(entity, "Owner", owner);
    }
    if has_id(entity, "minecraft:bee") || has_id(entity, "minecraft:zombified_piglin") {
        replace_string(entity, "HurtBy", "HurtBy");
    }
    if has_id(entity, "minecraft:fox")
        && let Some(trusted) = remove(entity, "TrustedUUIDs")
    {
        let fixed = list_of(Some(&trusted))
            .into_iter()
            .map(|uuid| uuid_from_longs(&uuid, "M", "L").unwrap_or(uuid))
            .collect();
        set(entity, "Trusted", Tag::List(fixed));
    }
    if has_id(entity, "minecraft:item") {
        replace_ml(entity, "Owner", "Owner");
        replace_ml(entity, "Thrower", "Thrower");
    }
    if has_id(entity, "minecraft:shulker_bullet") {
        replace_ml(entity, "Owner", "Owner");
        replace_ml(entity, "Target", "Target");
    }
    if has_id(entity, "minecraft:area_effect_cloud") || has_id(entity, "minecraft:evoker_fangs") {
        replace_least_most(entity, "OwnerUUID", "Owner");
    }
    if has_id(entity, "minecraft:zombie_villager") {
        replace_least_most(entity, "ConversionPlayer", "ConversionPlayer");
    }
    if has_id(entity, "minecraft:piglin")
        && let Some(brain) = get_mut(entity, "Brain")
        && let Some(memories) = get_mut(brain, "memories")
        && let Some(angry_at) = get_mut(memories, "minecraft:angry_at")
    {
        replace_string(angry_at, "value", "value");
    }
}

fn skull_owner(skull: &mut Tag) {
    let Some(mut owner) = remove(skull, "Owner") else {
        return;
    };
    replace_string(&mut owner, "Id", "Id");
    set(skull, "SkullOwner", owner);
}

fn level_uuids(level: &mut Tag) {
    if let Some(Tag::Compound(dimensions)) = get_mut(level, "DimensionData") {
        for dimension in dimensions.values_mut() {
            if let Some(fight) = get_mut(dimension, "DragonFight") {
                replace_least_most(fight, "DragonUUID", "Dragon");
            }
        }
    }
    replace_string(level, "WanderingTraderId", "WanderingTraderId");
    if let Some(Tag::Compound(events)) = get_mut(level, "CustomBossEvents") {
        for event in events.values_mut() {
            let players = get(event, "Players").cloned();
            if let Some(players) = players {
                let fixed = list_of(Some(&players))
                    .into_iter()
                    .map(|player| uuid_from_longs(&player, "M", "L").unwrap_or(player))
                    .collect();
                set(event, "Players", Tag::List(fixed));
            }
        }
    }
}
