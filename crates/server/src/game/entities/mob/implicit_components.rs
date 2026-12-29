use calcite_items::Value;
use calcite_nbt::Tag;

use super::variants::Variants;
use super::{MobKind, MobState};
use crate::game::entities::entity::Entity;
use crate::game::entities::loot_facts::component_value;

const MOOSHROOM_VARIANT: &str = "minecraft:mooshroom/variant";
const FROG_VARIANT: &str = "minecraft:frog/variant";
const HORSE_VARIANT: &str = "minecraft:horse/variant";
const LLAMA_VARIANT: &str = "minecraft:llama/variant";
const AXOLOTL_VARIANT: &str = "minecraft:axolotl/variant";
const VILLAGER_VARIANT: &str = "minecraft:villager/variant";
const SHEEP_COLOR: &str = "minecraft:sheep/color";
const SHULKER_COLOR: &str = "minecraft:shulker/color";
const PIG: [&str; 2] = ["minecraft:pig/variant", "minecraft:pig/sound_variant"];
const COW: [&str; 2] = ["minecraft:cow/variant", "minecraft:cow/sound_variant"];
const CHICKEN: [&str; 2] = [
    "minecraft:chicken/variant",
    "minecraft:chicken/sound_variant",
];
const RABBIT_VARIANT: &str = "minecraft:rabbit/variant";

pub(super) fn named(component: &str, name: &str) -> Option<(u16, Value)> {
    component_value(component, &Tag::String(name.to_owned()))
}

fn registry_variants(
    entity: &Entity,
    variants: &Variants,
    [variant, sound]: [&str; 2],
) -> Vec<(u16, Value)> {
    let found = [
        variants
            .variant(&entity.data)
            .and_then(|name| named(variant, name)),
        variants
            .sound_variant(&entity.data)
            .and_then(|name| named(sound, name)),
    ];
    found.into_iter().flatten().collect()
}

pub(super) fn collared(
    entity: &Entity,
    variants: &Variants,
    [variant, sound, collar]: [&str; 3],
    color: i32,
) -> Vec<(u16, Value)> {
    let mut found = registry_variants(entity, variants, [variant, sound]);
    found.extend(calcite_data::dye_name(color as usize).and_then(|color| named(collar, color)));
    found
}

pub fn implicit_components(entity: &Entity, mob: &MobState) -> Vec<(u16, Value)> {
    match &mob.kind {
        MobKind::Mooshroom(_) => named(
            MOOSHROOM_VARIANT,
            super::mooshroom::variant_name(&entity.data),
        )
        .into_iter()
        .collect(),
        MobKind::Sheep(_) => calcite_data::dye_name(super::sheep::color(&entity.data))
            .and_then(|color| named(SHEEP_COLOR, color))
            .into_iter()
            .collect(),
        MobKind::Pig(_) => registry_variants(entity, &super::pig::VARIANTS, PIG),
        MobKind::Cow(_) => registry_variants(entity, &super::cow::VARIANTS, COW),
        MobKind::Chicken(_) => registry_variants(entity, &super::chicken::VARIANTS, CHICKEN),
        MobKind::Frog(_) => super::frog::variant(&entity.data)
            .and_then(|name| named(FROG_VARIANT, name))
            .into_iter()
            .collect(),
        MobKind::Equine(_) => super::equine::coat_name(entity)
            .and_then(|name| named(HORSE_VARIANT, name))
            .or_else(|| {
                super::equine::llama_variant_name(entity)
                    .and_then(|name| named(LLAMA_VARIANT, name))
            })
            .into_iter()
            .collect(),
        MobKind::Aquatic(super::aquatic::Aquatic::Fish(fish)) => {
            super::aquatic::fish_components(fish, &entity.data)
        }
        MobKind::Axolotl(_) => named(AXOLOTL_VARIANT, super::axolotl::variant_name(&entity.data))
            .into_iter()
            .collect(),
        MobKind::Villager(_) => named(
            VILLAGER_VARIANT,
            super::villager::variant_name(&entity.data),
        )
        .into_iter()
        .collect(),
        MobKind::Zombie(_) if super::zombie_villager::of(entity).is_some() => named(
            VILLAGER_VARIANT,
            super::villager::variant_name_in(&entity.data, super::zombie_villager::DATA),
        )
        .into_iter()
        .collect(),
        MobKind::Rabbit(_) => named(RABBIT_VARIANT, super::rabbit::variant_name(&entity.data))
            .into_iter()
            .collect(),
        MobKind::Fauna(fauna) => super::fauna::implicit_components(fauna, entity),
        MobKind::Mannequin(mannequin) => vec![(
            crate::game::entities::data::profile_component(),
            mannequin.profile().clone(),
        )],
        MobKind::Golem(super::golem::Golem::Shulker(_)) => super::golem::shulker_dye(&entity.data)
            .and_then(calcite_data::dye_name)
            .and_then(|color| named(SHULKER_COLOR, color))
            .into_iter()
            .collect(),
        MobKind::Hostile(_) => super::hostile::sulfur_content_component(mob)
            .into_iter()
            .collect(),
        MobKind::Nautilus(nautilus) if nautilus.zombie => super::nautilus::variant(&entity.data)
            .and_then(|name| named(super::nautilus::VARIANT_COMPONENT, name))
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}
