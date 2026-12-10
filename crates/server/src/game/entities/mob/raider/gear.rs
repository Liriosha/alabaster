use std::sync::LazyLock;

use calcite_brigadier::StringReader;
use calcite_items::ItemStack;
use calcite_nbt::{Compound, Tag};
use serde::Deserialize;

use crate::game::entities::default_stack;

const BUILT_IN: &str = include_str!("../../../../../data/raiders.toml");

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct File {
    ominous_banner: BannerFile,
    weapons: Weapons,
    spawn_crossbow: SpawnCrossbow,
    raid_buffs: RaidBuffs,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct BannerFile {
    item: String,
    components: Vec<String>,
    captain_drop_chance: f32,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Weapons {
    pub pillager: String,
    pub vindicator: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct SpawnCrossbow {
    pub one_in: i32,
    pub provider: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct RaidBuffs {
    pub pillager_after_easy: String,
    pub pillager_after_normal: String,
    pub vindicator: String,
    pub vindicator_after_normal: String,
}

pub struct Gear {
    banner: ItemStack,
    pub captain_drop_chance: f32,
    pub weapons: Weapons,
    pub spawn_crossbow: SpawnCrossbow,
    pub raid_buffs: RaidBuffs,
}

fn stack_tag(item: &str, components: Option<Tag>) -> Tag {
    let mut stack = Compound::new();
    stack.insert("id".to_owned(), Tag::String(item.to_owned()));
    stack.insert("count".to_owned(), Tag::Int(1));
    if let Some(components) = components {
        stack.insert("components".to_owned(), components);
    }
    Tag::Compound(stack)
}

fn banner(file: &BannerFile) -> Result<ItemStack, String> {
    let mut banner = ItemStack::decode(&stack_tag(&file.item, None))
        .ok_or("the ominous banner item is not an item")?;
    for text in &file.components {
        let components = calcite_snbt::parse::<calcite_snbt::Problem>(&mut StringReader::new(text))
            .map_err(|_| format!("the ominous banner component {text} is not SNBT"))?;
        let part = ItemStack::decode(&stack_tag(&file.item, Some(components)))
            .ok_or_else(|| format!("the ominous banner component {text} does not decode"))?;
        banner.apply_components(&part.patch);
    }
    Ok(banner)
}

fn parse(text: &str) -> Result<Gear, String> {
    let file: File = toml::from_str(text).map_err(|error| error.to_string())?;
    let banner = banner(&file.ominous_banner)?;
    if file.spawn_crossbow.one_in <= 0 {
        return Err("spawn-crossbow one-in must be positive".to_owned());
    }
    Ok(Gear {
        banner,
        captain_drop_chance: file.ominous_banner.captain_drop_chance,
        weapons: file.weapons,
        spawn_crossbow: file.spawn_crossbow,
        raid_buffs: file.raid_buffs,
    })
}

static GEAR: LazyLock<Gear> =
    LazyLock::new(|| parse(BUILT_IN).expect("data/raiders.toml was checked at startup"));

pub fn check() -> Result<(), String> {
    parse(BUILT_IN)
        .map(|_| ())
        .map_err(|error| format!("data/raiders.toml: {error}"))
}

pub fn gear() -> &'static Gear {
    &GEAR
}

pub fn ominous_banner() -> Option<ItemStack> {
    Some(GEAR.banner.clone())
}

pub fn is_ominous_banner(stack: Option<&ItemStack>) -> bool {
    stack.is_some_and(|stack| {
        !stack.is_empty()
            && stack.count == GEAR.banner.count
            && stack.same_item_same_components(&GEAR.banner)
    })
}

pub fn weapon(name: &str) -> Option<ItemStack> {
    default_stack(name)
}
