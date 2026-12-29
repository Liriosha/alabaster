use calcite_java::JavaHashSet;
use calcite_nbt::{Compound, Tag};

use crate::fix::{Cx, FixFn, has_id};
use crate::fixes::shared::{rename_advancements, renamer};
use crate::id::namespaced;
use crate::layout::Ty;
use crate::raw::{restore, strip};
use crate::read::reread;
use crate::tag::{
    boolean, compound, get, get_mut, is_number, list_of, longs, number_bool, number_float,
    number_int, number_long, remove, rename_and_fix, rename_field, set, string, text, update,
};

const DEFAULT_DROP_CHANCE: f32 = 0.085;

const SADDLE_ITEM_ENTITIES: [&str; 8] = [
    "minecraft:horse",
    "minecraft:skeleton_horse",
    "minecraft:zombie_horse",
    "minecraft:donkey",
    "minecraft:mule",
    "minecraft:camel",
    "minecraft:llama",
    "minecraft:trader_llama",
];

const SADDLE_FLAG_ENTITIES: [&str; 2] = ["minecraft:pig", "minecraft:strider"];

const ADDITIONAL_TOOLTIP_COMPONENTS: [&str; 17] = [
    "minecraft:banner_patterns",
    "minecraft:bees",
    "minecraft:block_entity_data",
    "minecraft:block_state",
    "minecraft:bundle_contents",
    "minecraft:charged_projectiles",
    "minecraft:container",
    "minecraft:container_loot",
    "minecraft:firework_explosion",
    "minecraft:fireworks",
    "minecraft:instrument",
    "minecraft:map_id",
    "minecraft:painting/variant",
    "minecraft:pot_decorations",
    "minecraft:potion_contents",
    "minecraft:tropical_fish/pattern",
    "minecraft:written_book_content",
];

pub fn register(out: &mut Vec<(u32, FixFn)>) {
    out.push((42930, |cx| cx.each(Ty::Entity, drop_chances)));
    out.push((42940, |cx| {
        rename_block_property(
            cx,
            "minecraft:creaking_heart",
            "active",
            "creaking_heart_state",
            |value| if value == "true" { "awake" } else { "uprooted" }.to_owned(),
        );
    }));
    out.push((42960, |cx| {
        cx.entity("minecraft:area_effect_cloud", |cloud| {
            set(cloud, "potion_duration_scale", Tag::Float(0.25))
        })
    }));
    out.push((42970, |cx| {
        cx.each(Ty::SavedTickets, |saved| {
            if let Some(data) = get_mut(saved, "data") {
                rename_and_fix(data, "Forced", "tickets", |forced| {
                    Tag::List(longs(&forced).into_iter().map(forced_ticket).collect())
                });
            }
        });
    }));
    out.push((42990, spawner_item_variants));
    out.push((43000, saddle_slot));
    out.push((43010, |cx| cx.each(Ty::EntityEquipment, equipment_slots)));
    out.push((43030, |cx| cx.each_out(Ty::Entity, fall_distance_to_double)));
    out.push((43030, |cx| cx.each_out(Ty::Player, fall_distance_to_double)));
    out.push((43050, |cx| {
        rename_block_property(
            cx,
            "minecraft:test_block",
            "test_block_mode",
            "mode",
            str::to_owned,
        )
    }));
    out.push((43060, |cx| {
        cx.entity("minecraft:potion", |potion| {
            let item = get(potion, "Item")
                .and_then(|item| text(get(item, "id")))
                .map(namespaced)
                .unwrap_or_default();
            let id = if item == "minecraft:lingering_potion" {
                "minecraft:lingering_potion"
            } else {
                "minecraft:splash_potion"
            };
            set(potion, "id", string(id));
        });
    }));
    out.push((43070, |cx| cx.each(Ty::DataComponents, tooltip_display)));
    out.push((43090, |cx| {
        cx.each(Ty::SavedRaids, |saved| {
            if let Some(data) = get_mut(saved, "data") {
                rename_and_fix(data, "Raids", "raids", |raids| {
                    Tag::List(list_of(Some(&raids)).into_iter().map(raid).collect())
                });
                rename_field(data, "Tick", "tick");
                rename_field(data, "NextAvailableID", "next_id");
            }
        });
    }));
    out.push((43090, |cx| {
        cx.each(Ty::SavedTickets, |saved| {
            if let Some(data) = get_mut(saved, "data") {
                update(data, "tickets", |tickets| {
                    Tag::List(
                        list_of(Some(&tickets))
                            .into_iter()
                            .map(unpack_ticket_pos)
                            .collect(),
                    )
                });
            }
        });
    }));
    out.push((43110, |cx| {
        rename_advancements(
            cx,
            renamer(&[(
                "minecraft:nether/use_lodestone",
                "minecraft:adventure/use_lodestone",
            )]),
        )
    }));
    out.push((43120, player_equipment));
    out.push((43140, |cx| cx.each(Ty::Player, player_block_positions)));
    out.push((43140, |cx| cx.each(Ty::Entity, entity_block_positions)));
}

fn drop_chances(entity: &mut Tag) {
    let chances = |entity: &Tag, key: &str| -> Vec<f32> {
        list_of(get(entity, key))
            .iter()
            .map(|chance| number_float(Some(chance), DEFAULT_DROP_CHANCE))
            .collect()
    };
    let armor = chances(entity, "ArmorDropChances");
    let hands = chances(entity, "HandDropChances");
    let body = number_float(get(entity, "body_armor_drop_chance"), DEFAULT_DROP_CHANCE);
    for key in [
        "ArmorDropChances",
        "HandDropChances",
        "body_armor_drop_chance",
    ] {
        remove(entity, key);
    }
    let mut slots = Compound::new();
    for (names, chances) in [
        (&["feet", "legs", "chest", "head"][..], &armor),
        (&["mainhand", "offhand"][..], &hands),
    ] {
        for (name, &chance) in names.iter().zip(chances) {
            if chance != DEFAULT_DROP_CHANCE {
                slots.insert((*name).to_owned(), Tag::Float(chance));
            }
        }
    }
    if body != DEFAULT_DROP_CHANCE {
        slots.insert("body".to_owned(), Tag::Float(body));
    }
    if !slots.is_empty() {
        set(entity, "drop_chances", Tag::Compound(slots));
    }
}

fn rename_block_property(cx: &mut Cx, block: &str, old: &str, new: &str, fix: fn(&str) -> String) {
    cx.each(Ty::BlockState, |state| {
        if text(get(state, "Name")).is_some_and(|name| namespaced(name) == block)
            && let Some(properties) = get_mut(state, "Properties")
        {
            rename_and_fix(properties, old, new, |value| {
                Tag::String(fix(text(Some(&value)).unwrap_or("")))
            });
        }
    });
}

fn forced_ticket(chunk: i64) -> Tag {
    compound([
        ("type", string("minecraft:forced")),
        ("level", Tag::Int(31)),
        ("ticks_left", Tag::Long(0)),
        ("chunk_pos", Tag::Long(chunk)),
    ])
}

fn spawner_item_variants(cx: &mut Cx) {
    let input = cx.input();
    cx.each(Ty::ItemStack, |stack| {
        let id = text(get(stack, "id")).unwrap_or("").to_owned();
        let Some(components) = get_mut(stack, "components") else {
            return;
        };
        match id.as_str() {
            "minecraft:salmon_bucket" => bucket(components, |components, bucket| {
                if let Some(size) = get(bucket, "type").cloned() {
                    bucket_data_without(components, "type");
                    set(components, "minecraft:salmon/size", size);
                }
            }),
            "minecraft:axolotl_bucket" => bucket(components, |components, bucket| {
                if let Some(variant) = get(bucket, "Variant").filter(|variant| is_number(variant)) {
                    let name = match number_int(Some(variant), 0) {
                        1 => "wild",
                        2 => "gold",
                        3 => "cyan",
                        4 => "blue",
                        _ => "lucy",
                    };
                    bucket_data_without(components, "Variant");
                    set(components, "minecraft:axolotl/variant", string(name));
                }
            }),
            "minecraft:tropical_fish_bucket" => bucket(components, |components, bucket| {
                if let Some(variant) =
                    get(bucket, "BucketVariantTag").filter(|variant| is_number(variant))
                {
                    let packed = number_int(Some(variant), 0);
                    bucket_data_without(components, "BucketVariantTag");
                    set(
                        components,
                        "minecraft:tropical_fish/pattern",
                        string(fish_pattern(packed)),
                    );
                    set(
                        components,
                        "minecraft:tropical_fish/base_color",
                        string(dye_color(packed >> 16 & 0xff)),
                    );
                    set(
                        components,
                        "minecraft:tropical_fish/pattern_color",
                        string(dye_color(packed >> 24 & 0xff)),
                    );
                }
            }),
            "minecraft:painting" => {
                painting_variant(components);
                reread(input, Ty::DataComponents, components);
            }
            _ => {}
        }
    });
}

fn bucket(components: &mut Tag, fix: impl FnOnce(&mut Tag, &Tag)) {
    if let Some(bucket) = get(components, "minecraft:bucket_entity_data").cloned() {
        fix(components, &bucket);
    }
}

fn bucket_data_without(components: &mut Tag, key: &str) {
    if let Some(bucket) = get_mut(components, "minecraft:bucket_entity_data") {
        remove(bucket, key);
    }
}

fn fish_pattern(packed: i32) -> &'static str {
    match packed & 0xffff {
        1 => "flopper",
        256 => "sunstreak",
        257 => "stripey",
        512 => "snooper",
        513 => "glitter",
        768 => "dasher",
        769 => "blockfish",
        1024 => "brinely",
        1025 => "betty",
        1280 => "spotty",
        1281 => "clayfish",
        _ => "kob",
    }
}

pub fn dye_color(id: i32) -> &'static str {
    match id {
        1 => "orange",
        2 => "magenta",
        3 => "light_blue",
        4 => "yellow",
        5 => "lime",
        6 => "pink",
        7 => "gray",
        8 => "light_gray",
        9 => "cyan",
        10 => "purple",
        11 => "blue",
        12 => "brown",
        13 => "green",
        14 => "red",
        15 => "black",
        _ => "white",
    }
}

fn painting_variant(components: &mut Tag) {
    let Some(mut entity) = get(components, "minecraft:entity_data").cloned() else {
        return;
    };
    if text(get(&entity, "id")) != Some("minecraft:painting") {
        return;
    }
    let variant = remove(&mut entity, "variant");
    let mut without_id = entity.clone();
    strip(&mut without_id);
    remove(&mut without_id, "id");
    if matches!(&without_id, Tag::Compound(fields) if fields.is_empty()) {
        remove(components, "minecraft:entity_data");
    } else {
        set(components, "minecraft:entity_data", entity);
    }
    if let Some(variant) = variant {
        set(components, "minecraft:painting/variant", variant);
    }
}

fn saddle_slot(cx: &mut Cx) {
    let output = cx.output();
    cx.each(Ty::Entity, |entity| {
        let item = SADDLE_ITEM_ENTITIES.iter().any(|id| has_id(entity, id));
        let flag = SADDLE_FLAG_ENTITIES.iter().any(|id| has_id(entity, id));
        if !item && !flag {
            return;
        }
        if item {
            if get(entity, "SaddleItem").is_some() {
                rename_field(entity, "SaddleItem", "saddle");
                saddle_drop_chance(entity);
            }
        } else {
            let saddled = number_bool(get(entity, "Saddle"), false);
            remove(entity, "Saddle");
            if saddled {
                set(
                    entity,
                    "saddle",
                    compound([("id", string("minecraft:saddle")), ("count", Tag::Int(1))]),
                );
                saddle_drop_chance(entity);
            }
        }
        reread(output, Ty::Entity, entity);
    });
}

fn saddle_drop_chance(entity: &mut Tag) {
    let mut chances = get(entity, "drop_chances")
        .cloned()
        .unwrap_or_else(|| Tag::Compound(Compound::new()));
    set(&mut chances, "saddle", Tag::Float(2.0));
    set(entity, "drop_chances", chances);
}

fn equipment_slots(entity: &mut Tag) {
    let armor = list_of(get(entity, "ArmorItems"));
    let hands = list_of(get(entity, "HandItems"));
    let slot = |items: &[Tag], index: usize| {
        items
            .get(index)
            .filter(|item| matches!(get(item, "id"), Some(Tag::String(_))))
            .cloned()
    };
    let slots = [
        ("mainhand", slot(&hands, 0)),
        ("offhand", slot(&hands, 1)),
        ("feet", slot(&armor, 0)),
        ("legs", slot(&armor, 1)),
        ("chest", slot(&armor, 2)),
        ("head", slot(&armor, 3)),
        ("body", get(entity, "body_armor_item").cloned()),
        ("saddle", get(entity, "saddle").cloned()),
    ];
    for field in ["ArmorItems", "HandItems", "body_armor_item", "saddle"] {
        restore(entity, field);
    }
    let equipment: Compound = slots
        .into_iter()
        .filter_map(|(name, item)| Some((name.to_owned(), item?)))
        .collect();
    if !equipment.is_empty() {
        set(entity, "equipment", Tag::Compound(equipment));
    }
}

fn fall_distance_to_double(entity: &mut Tag) {
    rename_and_fix(entity, "FallDistance", "fall_distance", |distance| {
        Tag::Double(f64::from(number_float(Some(&distance), 0.0)))
    });
}

fn tooltip_display(components: &mut Tag) {
    let mut hidden: JavaHashSet<String> = JavaHashSet::default();
    for id in ["minecraft:can_place_on", "minecraft:can_break"] {
        if let Some(component) = get_mut(components, id)
            && let Some(predicates) = get(component, "predicates").cloned()
        {
            if !number_bool(get(component, "show_in_tooltip"), true) {
                hidden.insert(id.to_owned());
            }
            *component = predicates;
        }
    }
    for (id, unwrap) in [
        ("minecraft:trim", None),
        ("minecraft:unbreakable", None),
        ("minecraft:dyed_color", Some("rgb")),
        ("minecraft:attribute_modifiers", Some("modifiers")),
        ("minecraft:enchantments", Some("levels")),
        ("minecraft:stored_enchantments", Some("levels")),
        ("minecraft:jukebox_playable", Some("song")),
    ] {
        if let Some(component) = get_mut(components, id) {
            if !number_bool(get(component, "show_in_tooltip"), true) {
                hidden.insert(id.to_owned());
            }
            remove(component, "show_in_tooltip");
            if let Some(inner) = unwrap.and_then(|field| get(component, field).cloned()) {
                *component = inner;
            }
        }
    }
    let hide_tooltip = remove(components, "minecraft:hide_tooltip").is_some();
    if remove(components, "minecraft:hide_additional_tooltip").is_some() {
        for id in ADDITIONAL_TOOLTIP_COMPONENTS {
            if get(components, id).is_some() {
                hidden.insert(id.to_owned());
            }
        }
    }
    if hidden.is_empty() && !hide_tooltip {
        return;
    }
    let hidden = hidden.drain().into_iter().map(Tag::String).collect();
    set(
        components,
        "minecraft:tooltip_display",
        compound([
            ("hide_tooltip", boolean(hide_tooltip)),
            ("hidden_components", Tag::List(hidden)),
        ]),
    );
}

fn inline_block_pos(tag: &mut Tag, x: &str, y: &str, z: &str, new: &str) {
    let coordinate = |key: &str| {
        get(tag, key)
            .filter(|value| is_number(value))
            .map(|value| number_int(Some(value), 0))
    };
    if let (Some(x_value), Some(y_value), Some(z_value)) =
        (coordinate(x), coordinate(y), coordinate(z))
    {
        for key in [x, y, z] {
            remove(tag, key);
        }
        set(tag, new, Tag::IntArray(vec![x_value, y_value, z_value]));
    }
}

fn raid(mut raid: Tag) -> Tag {
    inline_block_pos(&mut raid, "CX", "CY", "CZ", "center");
    for (old, new) in [
        ("Id", "id"),
        ("Started", "started"),
        ("Active", "active"),
        ("TicksActive", "ticks_active"),
        ("BadOmenLevel", "raid_omen_level"),
        ("GroupsSpawned", "groups_spawned"),
        ("PreRaidTicks", "cooldown_ticks"),
        ("PostRaidTicks", "post_raid_ticks"),
        ("TotalHealth", "total_health"),
        ("NumGroups", "group_count"),
        ("Status", "status"),
        ("HeroesOfTheVillage", "heroes_of_the_village"),
    ] {
        rename_field(&mut raid, old, new);
    }
    raid
}

fn unpack_ticket_pos(mut ticket: Tag) -> Tag {
    update(&mut ticket, "chunk_pos", |pos| {
        let key = number_long(Some(&pos), 0);
        Tag::IntArray(vec![key as i32, (key >> 32) as i32])
    });
    ticket
}

fn player_equipment(cx: &mut Cx) {
    let output = cx.output();
    cx.each(Ty::Player, |player| {
        let mut equipment = Compound::new();
        update(player, "Inventory", |inventory| {
            let kept = list_of(Some(&inventory))
                .into_iter()
                .filter_map(|mut item| {
                    let slot = match number_int(get(&item, "Slot"), -1) {
                        100 => "feet",
                        101 => "legs",
                        102 => "chest",
                        103 => "head",
                        -106 => "offhand",
                        _ => return Some(item),
                    };
                    remove(&mut item, "Slot");
                    equipment.insert(slot.to_owned(), item);
                    None
                })
                .collect();
            Tag::List(kept)
        });
        set(player, "equipment", Tag::Compound(equipment));
        reread(output, Ty::Player, player);
    });
}

fn player_block_positions(player: &mut Tag) {
    inline_block_pos(
        player,
        "SleepingX",
        "SleepingY",
        "SleepingZ",
        "sleeping_pos",
    );
    let spawn = |key: &str| {
        get(player, key)
            .filter(|value| is_number(value))
            .map(|value| number_int(Some(value), 0))
    };
    if let (Some(x), Some(y), Some(z)) = (spawn("SpawnX"), spawn("SpawnY"), spawn("SpawnZ")) {
        let mut respawn = compound([("pos", Tag::IntArray(vec![x, y, z]))]);
        for (old, new) in [
            ("SpawnAngle", "angle"),
            ("SpawnDimension", "dimension"),
            ("SpawnForced", "forced"),
        ] {
            if let Some(value) = get(player, old).cloned() {
                set(&mut respawn, new, value);
            }
        }
        for key in [
            "SpawnX",
            "SpawnY",
            "SpawnZ",
            "SpawnAngle",
            "SpawnDimension",
            "SpawnForced",
        ] {
            remove(player, key);
        }
        set(player, "respawn", respawn);
    }
    if let Some(entered) = remove(player, "enteredNetherPosition") {
        let axis = |key: &str| {
            Tag::Double(
                get(&entered, key)
                    .and_then(Tag::double_value)
                    .unwrap_or(0.0),
            )
        };
        set(
            player,
            "entered_nether_pos",
            Tag::List(vec![axis("x"), axis("y"), axis("z")]),
        );
    }
}

fn entity_block_positions(entity: &mut Tag) {
    inline_block_pos(
        entity,
        "SleepingX",
        "SleepingY",
        "SleepingZ",
        "sleeping_pos",
    );
    if has_id(entity, "minecraft:vex") {
        rename_field(entity, "LifeTicks", "life_ticks");
        inline_block_pos(entity, "BoundX", "BoundY", "BoundZ", "bound_pos");
    }
    if has_id(entity, "minecraft:phantom") {
        rename_field(entity, "Size", "size");
        inline_block_pos(entity, "AX", "AY", "AZ", "anchor_pos");
    }
    if has_id(entity, "minecraft:turtle") {
        for key in ["TravelPosX", "TravelPosY", "TravelPosZ"] {
            remove(entity, key);
        }
        inline_block_pos(entity, "HomePosX", "HomePosY", "HomePosZ", "home_pos");
        rename_field(entity, "HasEgg", "has_egg");
    }
    if [
        "minecraft:item_frame",
        "minecraft:glow_item_frame",
        "minecraft:painting",
        "minecraft:leash_knot",
    ]
    .iter()
    .any(|id| has_id(entity, id))
    {
        inline_block_pos(entity, "TileX", "TileY", "TileZ", "block_pos");
    }
}
