mod block_states;
mod flattening;
mod generator;
mod later;
mod leaves;
mod packed;
mod palette;
mod palette_blocks;
mod protochunk;
mod stats;

use std::collections::HashSet;
use std::sync::OnceLock;

use calcite_nbt::Tag;

use crate::fix::{Cx, FixFn};
use crate::fixes::shared::{rename_advancements, rename_blocks, rename_items, renamer};
use crate::id::namespaced;
use crate::layout::Ty;
use crate::tables::{
    ADVANCEMENTS, COD_SALMON, COD_SALMON_EGGS, CORAL, CORAL_FANS, ITEM_FLATTENING, Lookup, RECIPES,
    RECIPES_RENAMENING, THE_RENAMENING_BLOCKS, THE_RENAMENING_ENTITIES, THE_RENAMENING_ITEMS,
};
use crate::tag::get_mut;

const PUFFERFISH_EGGS: &[(&str, &str)] = &[(
    "minecraft:puffer_fish_spawn_egg",
    "minecraft:pufferfish_spawn_egg",
)];
const SEAGRASS: &[(&str, &str)] = &[
    ("minecraft:sea_grass", "minecraft:seagrass"),
    ("minecraft:tall_sea_grass", "minecraft:tall_seagrass"),
];
const PRISMARINE: &[(&str, &str)] = &[
    (
        "minecraft:prismarine_bricks_slab",
        "minecraft:prismarine_brick_slab",
    ),
    (
        "minecraft:prismarine_bricks_stairs",
        "minecraft:prismarine_brick_stairs",
    ),
];
const FLOWING: &[(&str, &str)] = &[
    ("minecraft:flowing_water", "minecraft:water"),
    ("minecraft:flowing_lava", "minecraft:lava"),
];
const KELP_BLOCKS: &[(&str, &str)] = &[
    ("minecraft:kelp_top", "minecraft:kelp"),
    ("minecraft:kelp", "minecraft:kelp_plant"),
];
const KELP_ITEMS: &[(&str, &str)] = &[("minecraft:kelp_top", "minecraft:kelp")];
const MELON_BLOCKS: &[(&str, &str)] = &[("minecraft:melon_block", "minecraft:melon")];
const MELON_ITEMS: &[(&str, &str)] = &[
    ("minecraft:melon_block", "minecraft:melon"),
    ("minecraft:melon", "minecraft:melon_slice"),
    (
        "minecraft:speckled_melon",
        "minecraft:glistering_melon_slice",
    ),
];
const SHULKER_BOXES: &[(&str, &str)] = &[("minecraft:purple_shulker_box", "minecraft:shulker_box")];
const SWIM_STATS: &[(&str, &str)] = &[
    ("minecraft:swim_one_cm", "minecraft:walk_on_water_one_cm"),
    ("minecraft:dive_one_cm", "minecraft:walk_under_water_one_cm"),
];

pub fn text_json(text: &str) -> String {
    let mut out = String::from("{\"text\":");
    calcite_java::gson::push_string(&mut out, text, false);
    out.push('}');
    out
}

pub fn update_each(list: &mut Tag, mut f: impl FnMut(&mut Tag)) {
    if let Tag::List(items) = list {
        items.iter_mut().for_each(&mut f);
    }
}

pub fn flatten_item(name: &str, data: i32) -> Option<&'static str> {
    static MAP: Lookup = Lookup::new(ITEM_FLATTENING);
    static IDS: OnceLock<HashSet<&'static str>> = OnceLock::new();
    let ids = IDS.get_or_init(|| {
        ITEM_FLATTENING
            .iter()
            .map(|(key, _)| key.split_once('.').map_or(*key, |(id, _)| id))
            .collect()
    });
    if !ids.contains(name) {
        return None;
    }
    MAP.get(&format!("{name}.{data}"))
        .or_else(|| MAP.get(&format!("{name}.0")))
}

fn namespaced_renamer(
    pairs: &'static [(&'static str, &'static str)],
) -> impl Fn(&str) -> Option<String> {
    let lookup = renamer(pairs);
    move |id| lookup(&namespaced(id))
}

fn renamening_item(id: &str) -> Option<String> {
    let id = namespaced(id);
    renamer(THE_RENAMENING_BLOCKS)(&id).or_else(|| renamer(THE_RENAMENING_ITEMS)(&id))
}

fn rename_entities(cx: &mut Cx, rename: impl Fn(&str) -> Option<String>) {
    cx.each(Ty::Entity, |entity| {
        if let Some(Tag::String(id)) = get_mut(entity, "id")
            && let Some(new) = rename(&namespaced(id))
        {
            *id = new;
        }
    });
    cx.each(Ty::EntityName, |name| {
        if let Tag::String(id) = name
            && let Some(new) = rename(id)
        {
            *id = new;
        }
    });
}

fn renamening_entity(id: &str) -> Option<String> {
    let bred = id
        .strip_prefix("minecraft:bred_")
        .map(|rest| format!("minecraft:{rest}"));
    let base = bred.as_deref().unwrap_or(id);
    renamer(THE_RENAMENING_ENTITIES)(base).or(bred)
}

fn rename_recipes(cx: &mut Cx, pairs: &'static [(&'static str, &'static str)]) {
    let rename = namespaced_renamer(pairs);
    cx.each(Ty::Recipe, |recipe| {
        if let Tag::String(id) = recipe
            && let Some(new) = rename(id)
        {
            *id = new;
        }
    });
}

pub fn register(out: &mut Vec<(u32, FixFn)>) {
    out.push((14500, flattening::block_states));
    out.push((14511, flattening::chunk_palettes));
    out.push((14512, flattening::pistons));
    out.push((14513, flattening::entity_block_states));
    out.push((14513, flattening::map_ids));
    out.push((14514, flattening::block_names));
    out.push((14514, flattening::item_flattening));
    out.push((14515, flattening::remove_block_entity_tags));
    out.push((14515, flattening::spawn_eggs));
    out.push((14515, flattening::wolf_colors));
    out.push((14515, flattening::banner_colors));
    out.push((14515, generator::flat_generator_info));
    out.push((14516, stats::stats_counter));
    out.push((14516, flattening::jukeboxes));
    out.push((14517, flattening::villager_trades));
    out.push((14560, later::item_frames));
    out.push((14580, later::entity_custom_names));
    out.push((14580, later::item_custom_names));
    out.push((14580, later::block_entity_custom_names));
    out.push((14600, later::painting_motives));
    out.push((14660, protochunk::proto_chunks));
    out.push((14740, later::colorless_shulkers));
    out.push((14740, |cx| {
        rename_blocks(cx, namespaced_renamer(SHULKER_BOXES))
    }));
    out.push((14740, |cx| {
        rename_items(cx, namespaced_renamer(SHULKER_BOXES))
    }));
    out.push((14750, |cx| rename_blocks(cx, namespaced_renamer(FLOWING))));
    out.push((14800, |cx| rename_blocks(cx, namespaced_renamer(CORAL))));
    out.push((14800, |cx| rename_items(cx, namespaced_renamer(CORAL))));
    out.push((14830, |cx| {
        rename_entities(cx, |id| {
            (id == "minecraft:puffer_fish").then(|| "minecraft:pufferfish".to_owned())
        })
    }));
    out.push((14830, |cx| {
        rename_items(cx, namespaced_renamer(PUFFERFISH_EGGS))
    }));
    out.push((14840, |cx| rename_items(cx, namespaced_renamer(SEAGRASS))));
    out.push((14840, |cx| rename_blocks(cx, namespaced_renamer(SEAGRASS))));
    out.push((14840, protochunk::heightmaps));
    out.push((14860, |cx| rename_entities(cx, renamer(COD_SALMON))));
    out.push((14860, |cx| {
        rename_items(cx, namespaced_renamer(COD_SALMON_EGGS))
    }));
    out.push((14870, |cx| rename_items(cx, namespaced_renamer(PRISMARINE))));
    out.push((14870, |cx| {
        rename_blocks(cx, namespaced_renamer(PRISMARINE))
    }));
    out.push((14880, |cx| {
        rename_blocks(cx, namespaced_renamer(KELP_BLOCKS))
    }));
    out.push((14880, |cx| rename_items(cx, namespaced_renamer(KELP_ITEMS))));
    out.push((14880, later::command_block_names));
    out.push((14880, later::command_minecart_names));
    out.push((14880, later::igloo_metadata));
    out.push((14900, |cx| {
        rename_blocks(cx, namespaced_renamer(MELON_BLOCKS))
    }));
    out.push((14900, |cx| {
        rename_items(cx, namespaced_renamer(MELON_ITEMS))
    }));
    out.push((14920, later::structure_templates));
    out.push((14940, later::enchantment_names));
    out.push((14960, leaves::leaves));
    out.push((15000, later::keep_packed));
    out.push((15010, |cx| rename_advancements(cx, renamer(ADVANCEMENTS))));
    out.push((15020, |cx| rename_recipes(cx, RECIPES)));
    out.push((15060, generator::generator_options));
    out.push((15100, |cx| {
        rename_blocks(cx, namespaced_renamer(THE_RENAMENING_BLOCKS))
    }));
    out.push((15100, |cx| rename_items(cx, renamening_item)));
    out.push((15100, |cx| rename_recipes(cx, RECIPES_RENAMENING)));
    out.push((15100, |cx| rename_entities(cx, renamening_entity)));
    out.push((15100, |cx| stats::rename_custom_stats(cx, SWIM_STATS)));
    out.push((15140, |cx| {
        stats::display_names_to_components(cx, Ty::Objective)
    }));
    out.push((15140, |cx| stats::display_names_to_components(cx, Ty::Team)));
    out.push((15140, stats::objective_render_types));
    out.push((15150, |cx| {
        rename_blocks(cx, namespaced_renamer(CORAL_FANS))
    }));
    out.push((16240, leaves::trapped_chests));
}
