use calcite_nbt::{Compound, Tag};

use crate::fixes::v3818_items::{StackData, empty, hidden, is_empty};
use crate::tag::{
    as_double, boolean, compound, get, is_number, list_of, number_bool, number_int, remove,
    rename_field, set, string, text,
};

const POTION_HOLDERS: [&str; 4] = [
    "minecraft:potion",
    "minecraft:splash_potion",
    "minecraft:lingering_potion",
    "minecraft:tipped_arrow",
];

const BUCKETED_MOBS: [&str; 6] = [
    "minecraft:pufferfish_bucket",
    "minecraft:salmon_bucket",
    "minecraft:cod_bucket",
    "minecraft:tropical_fish_bucket",
    "minecraft:axolotl_bucket",
    "minecraft:tadpole_bucket",
];

const BUCKETED_MOB_TAGS: [&str; 10] = [
    "NoAI",
    "Silent",
    "NoGravity",
    "Glowing",
    "Invulnerable",
    "Health",
    "Age",
    "Variant",
    "HuntingCooldown",
    "BucketVariantTag",
];

const MAP_DECORATION_TYPES: [&str; 34] = [
    "player",
    "frame",
    "red_marker",
    "blue_marker",
    "target_x",
    "target_point",
    "player_off_map",
    "player_off_limits",
    "mansion",
    "monument",
    "banner_white",
    "banner_orange",
    "banner_magenta",
    "banner_light_blue",
    "banner_yellow",
    "banner_lime",
    "banner_pink",
    "banner_gray",
    "banner_light_gray",
    "banner_cyan",
    "banner_purple",
    "banner_blue",
    "banner_brown",
    "banner_green",
    "banner_red",
    "banner_black",
    "red_x",
    "village_desert",
    "village_plains",
    "village_savanna",
    "village_snowy",
    "village_taiga",
    "jungle_temple",
    "swamp_hut",
];

pub fn by_item(stack: &mut StackData) {
    match stack.item.as_str() {
        "minecraft:crossbow" => {
            stack.remove_tag("Charged");
            move_unless_empty_list(stack, "ChargedProjectiles", "minecraft:charged_projectiles");
        }
        "minecraft:bundle" => move_unless_empty_list(stack, "Items", "minecraft:bundle_contents"),
        "minecraft:filled_map" => {
            stack.move_tag("map", "minecraft:map_id");
            map_decorations(stack);
        }
        id if POTION_HOLDERS.contains(&id) => potion_contents(stack),
        "minecraft:writable_book" => {
            if let Some(pages) = book_pages(stack) {
                stack.set_component(
                    "minecraft:writable_book_content",
                    compound([("pages", pages)]),
                );
            }
        }
        "minecraft:written_book" => written_book(stack),
        "minecraft:suspicious_stew" => {
            stack.move_tag("effects", "minecraft:suspicious_stew_effects")
        }
        "minecraft:debug_stick" => stack.move_tag("DebugProperty", "minecraft:debug_stick_state"),
        id if BUCKETED_MOBS.contains(&id) => {
            let mut data = empty();
            for key in BUCKETED_MOB_TAGS {
                stack.move_tag_into(key, &mut data, key);
            }
            if !is_empty(&data) {
                stack.set_component("minecraft:bucket_entity_data", data);
            }
        }
        "minecraft:goat_horn" => stack.move_tag("instrument", "minecraft:instrument"),
        "minecraft:knowledge_book" => stack.move_tag("Recipes", "minecraft:recipes"),
        "minecraft:compass" => lodestone_tracker(stack),
        "minecraft:firework_rocket" => stack.fix_sub_tag("Fireworks", true, fireworks),
        "minecraft:firework_star" => {
            stack.fix_sub_tag("Explosion", true, |stack, mut explosion| {
                stack.set_component(
                    "minecraft:firework_explosion",
                    firework_explosion(explosion.clone()),
                );
                for key in ["Type", "Colors", "FadeColors", "Trail", "Flicker"] {
                    remove(&mut explosion, key);
                }
                explosion
            })
        }
        "minecraft:player_head" => {
            if let Some(owner) = stack.remove_tag("SkullOwner") {
                stack.set_component("minecraft:profile", fix_profile(&owner));
            }
        }
        _ => {}
    }
}

fn move_unless_empty_list(stack: &mut StackData, key: &str, ty: &str) {
    if let Some(value) = stack.remove_tag(key)
        && !matches!(&value, Tag::List(items) if items.is_empty())
    {
        stack.set_component(ty, value);
    }
}

pub fn enchantments(stack: &mut StackData, key: &str, ty: &str, hide: bool) {
    let raw = stack.remove_tag(key);
    let parsed: Vec<(String, i32)> = list_of(raw.as_ref())
        .iter()
        .filter_map(|entry| {
            let id = text(get(entry, "id"))?;
            let level = get(entry, "lvl").filter(|level| is_number(level))?;
            Some((id.to_owned(), number_int(Some(level), 0).clamp(0, 255)))
        })
        .filter(|(_, level)| *level > 0)
        .collect();
    if !parsed.is_empty() || hide {
        let levels: Compound = parsed
            .iter()
            .map(|(id, level)| (id.clone(), Tag::Int(*level)))
            .collect();
        let mut component = compound([("levels", Tag::Compound(levels))]);
        hidden(&mut component, hide);
        stack.set_component(ty, component);
    }
    if raw.is_some() && parsed.is_empty() {
        stack.set_component("minecraft:enchantment_glint_override", boolean(true));
    }
}

pub fn block_predicates(stack: &mut StackData, key: &str, ty: &str, hide: bool) {
    let Some(old) = stack.remove_tag(key) else {
        return;
    };
    let predicates = list_of(Some(&old))
        .into_iter()
        .map(|value| match &value {
            Tag::String(text) => block_predicate(text),
            _ => value,
        })
        .collect();
    let mut component = compound([("predicates", Tag::List(predicates))]);
    hidden(&mut component, hide);
    stack.set_component(ty, component);
}

fn java_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c <= ' ')
}

fn block_predicate(text: &str) -> Tag {
    let start_properties = text.find('[');
    let start_nbt = text.find('{');
    let mut name_end = start_properties.unwrap_or(text.len());
    if let Some(start) = start_nbt {
        name_end = name_end.min(start);
    }
    let mut predicate = compound([("blocks", string(java_trim(&text[..name_end])))]);
    if let (Some(start), Some(end)) = (start_properties, text.find(']'))
        && let Some(inside) = text.get(start + 1..end)
    {
        let mut properties = Compound::new();
        for property in inside.split(',') {
            if let Some(at) = property.find('=') {
                properties.insert(
                    java_trim(&property[..at]).to_owned(),
                    string(java_trim(&property[at + 1..])),
                );
            }
        }
        set(&mut predicate, "state", Tag::Compound(properties));
    }
    if let (Some(start), Some(end)) = (start_nbt, text.find('}'))
        && let Some(nbt) = text.get(start..end + 1)
    {
        set(&mut predicate, "nbt", string(nbt));
    }
    predicate
}

pub fn attribute_modifiers(stack: &mut StackData, hide: bool) {
    let Some(raw) = stack.remove_tag("AttributeModifiers") else {
        return;
    };
    let modifiers = list_of(Some(&raw)).iter().map(attribute_modifier).collect();
    let mut component = compound([("modifiers", Tag::List(modifiers))]);
    hidden(&mut component, hide);
    stack.set_component("minecraft:attribute_modifiers", component);
}

fn attribute_modifier(input: &Tag) -> Tag {
    let mut modifier = compound([
        ("name", string("")),
        ("amount", Tag::Double(0.0)),
        ("operation", string("add_value")),
    ]);
    for (from, to) in [
        ("AttributeName", "type"),
        ("Slot", "slot"),
        ("UUID", "uuid"),
        ("Name", "name"),
        ("Amount", "amount"),
    ] {
        if let Some(value) = get(input, from) {
            set(&mut modifier, to, value.clone());
        }
    }
    if let Some(operation) = get(input, "Operation") {
        let name = match number_int(Some(operation), 0) {
            1 => "add_multiplied_base",
            2 => "add_multiplied_total",
            _ => "add_value",
        };
        set(&mut modifier, "operation", string(name));
    }
    modifier
}

fn map_decorations(stack: &mut StackData) {
    let mut decorations = Compound::new();
    for decoration in list_of(stack.remove_tag("Decorations").as_ref()) {
        let id = match get(&decoration, "id") {
            Some(Tag::String(id)) => id.clone(),
            Some(_) => continue,
            None => String::new(),
        };
        if decorations.contains_key(&id) {
            continue;
        }
        let kind = usize::try_from(number_int(get(&decoration, "type"), 0))
            .ok()
            .and_then(|index| MAP_DECORATION_TYPES.get(index))
            .unwrap_or(&"player");
        let value = compound([
            ("type", string(kind)),
            ("x", Tag::from_double(as_double(get(&decoration, "x"), 0.0))),
            ("z", Tag::from_double(as_double(get(&decoration, "z"), 0.0))),
            (
                "rotation",
                Tag::from_float(as_double(get(&decoration, "rot"), 0.0) as f32),
            ),
        ]);
        decorations.insert(id, value);
    }
    if !decorations.is_empty() {
        stack.set_component("minecraft:map_decorations", Tag::Compound(decorations));
    }
}

fn potion_contents(stack: &mut StackData) {
    let mut contents = empty();
    if let Some(Tag::String(potion)) = stack.remove_tag("Potion")
        && potion != "minecraft:empty"
    {
        set(&mut contents, "potion", Tag::String(potion));
    }
    stack.move_tag_into("CustomPotionColor", &mut contents, "custom_color");
    stack.move_tag_into("custom_potion_effects", &mut contents, "custom_effects");
    if !is_empty(&contents) {
        stack.set_component("minecraft:potion_contents", contents);
    }
}

fn book_pages(stack: &mut StackData) -> Option<Tag> {
    let pages: Vec<String> = list_of(stack.remove_tag("pages").as_ref())
        .iter()
        .map(|page| text(Some(page)).unwrap_or("").to_owned())
        .collect();
    let filtered = stack.remove_tag("filtered_pages");
    if pages.is_empty() {
        return None;
    }
    let filtered_page = |index: usize| match &filtered {
        Some(Tag::Compound(entries)) => entries
            .get(&index.to_string())
            .map(|page| text(Some(page)).unwrap_or("")),
        _ => None,
    };
    Some(Tag::List(
        pages
            .iter()
            .enumerate()
            .map(|(index, page)| filtered_text(page, filtered_page(index)))
            .collect(),
    ))
}

fn filtered_text(raw: &str, filtered: Option<&str>) -> Tag {
    let mut text = compound([("raw", string(raw))]);
    if let Some(filtered) = filtered {
        set(&mut text, "filtered", string(filtered));
    }
    text
}

fn written_book(stack: &mut StackData) {
    let pages = book_pages(stack);
    let title = stack.remove_tag("title");
    let filtered_title = stack.remove_tag("filtered_title");
    let mut content = compound([(
        "title",
        filtered_text(
            text(title.as_ref()).unwrap_or(""),
            text(filtered_title.as_ref()),
        ),
    )]);
    for key in ["author", "resolved", "generation"] {
        stack.move_tag_into(key, &mut content, key);
    }
    if let Some(pages) = pages {
        set(&mut content, "pages", pages);
    }
    stack.set_component("minecraft:written_book_content", content);
}

fn lodestone_tracker(stack: &mut StackData) {
    let pos = stack.remove_tag("LodestonePos");
    let dimension = stack.remove_tag("LodestoneDimension");
    if pos.is_none() && dimension.is_none() {
        return;
    }
    let tracked = number_bool(stack.remove_tag("LodestoneTracked").as_ref(), true);
    let mut tracker = empty();
    if let (Some(pos), Some(dimension)) = (pos, dimension) {
        set(
            &mut tracker,
            "target",
            compound([("pos", pos), ("dimension", dimension)]),
        );
    }
    if !tracked {
        set(&mut tracker, "tracked", boolean(false));
    }
    stack.set_component("minecraft:lodestone_tracker", tracker);
}

fn fireworks(stack: &mut StackData, mut fireworks: Tag) -> Tag {
    let explosions = list_of(get(&fireworks, "Explosions"))
        .into_iter()
        .map(firework_explosion)
        .collect();
    let flight = number_int(get(&fireworks, "Flight"), 0);
    stack.set_component(
        "minecraft:fireworks",
        compound([
            ("explosions", Tag::List(explosions)),
            ("flight_duration", Tag::Byte(flight as i8)),
        ]),
    );
    remove(&mut fireworks, "Explosions");
    remove(&mut fireworks, "Flight");
    fireworks
}

fn firework_explosion(mut explosion: Tag) -> Tag {
    let shape = match number_int(get(&explosion, "Type"), 0) {
        1 => "large_ball",
        2 => "star",
        3 => "creeper",
        4 => "burst",
        _ => "small_ball",
    };
    set(&mut explosion, "shape", string(shape));
    remove(&mut explosion, "Type");
    rename_field(&mut explosion, "Colors", "colors");
    rename_field(&mut explosion, "FadeColors", "fade_colors");
    rename_field(&mut explosion, "Trail", "has_trail");
    rename_field(&mut explosion, "Flicker", "has_twinkle");
    explosion
}

pub fn fix_profile(owner: &Tag) -> Tag {
    if let Tag::String(name) = owner {
        return if valid_player_name(name) {
            compound([("name", string(name))])
        } else {
            empty()
        };
    }
    let mut profile = empty();
    let name = text(get(owner, "Name")).unwrap_or("");
    if valid_player_name(name) {
        set(&mut profile, "name", string(name));
    }
    if let Some(id) = get(owner, "Id") {
        set(&mut profile, "id", id.clone());
    }
    if let Some(properties) = profile_properties(get(owner, "Properties")) {
        set(&mut profile, "properties", properties);
    }
    profile
}

fn valid_player_name(name: &str) -> bool {
    name.len() <= 16 && name.bytes().all(|byte| byte > 32 && byte < 127)
}

fn profile_properties(properties: Option<&Tag>) -> Option<Tag> {
    let Some(Tag::Compound(entries)) = properties else {
        return None;
    };
    if entries.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for (name, values) in entries.iter_java_order() {
        for property in list_of(Some(values)) {
            let mut entry = compound([
                ("name", string(name)),
                ("value", string(text(get(&property, "Value")).unwrap_or(""))),
            ]);
            if let Some(signature) = text(get(&property, "Signature")) {
                set(&mut entry, "signature", string(signature));
            }
            out.push(entry);
        }
    }
    Some(Tag::List(out))
}
