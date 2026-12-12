use calcite_items::{ItemStack, Value};

use super::super::MobKind;
use super::super::implicit_components::{collared, named};
use super::super::variants::Variants;
use super::{Fauna, cat, fox, parrot, wolf};
use crate::game::entities::data::SynchedData;
use crate::game::entities::entity::{Behavior, Entity};

const WOLF_COMPONENTS: [&str; 3] = [
    "minecraft:wolf/variant",
    "minecraft:wolf/sound_variant",
    "minecraft:wolf/collar",
];
const CAT_COMPONENTS: [&str; 3] = [
    "minecraft:cat/variant",
    "minecraft:cat/sound_variant",
    "minecraft:cat/collar",
];
const FOX_VARIANT: &str = "minecraft:fox/variant";
const PARROT_VARIANT: &str = "minecraft:parrot/variant";

pub fn implicit_components(fauna: &Fauna, entity: &Entity) -> Vec<(u16, Value)> {
    match fauna {
        Fauna::Wolf(_) => collared(
            entity,
            &wolf::VARIANTS,
            WOLF_COMPONENTS,
            wolf::collar_color(&entity.data),
        ),
        Fauna::Cat(_) => collared(
            entity,
            &cat::VARIANTS,
            CAT_COMPONENTS,
            cat::collar_color(&entity.data),
        ),
        Fauna::Fox(_) => named(FOX_VARIANT, fox::variant_name(&entity.data))
            .into_iter()
            .collect(),
        Fauna::Parrot(_) => named(PARROT_VARIANT, parrot::variant_name(&entity.data))
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

fn reference(stack: &ItemStack, component: &str) -> Option<u32> {
    match stack.component(component) {
        Some(Value::Reference(id)) => Some(*id),
        _ => None,
    }
}

fn enum_index(stack: &ItemStack, component: &str) -> Option<i32> {
    match stack.component(component) {
        Some(Value::Enum(index)) => Some(i32::from(*index)),
        _ => None,
    }
}

fn apply_collared(
    data: &mut SynchedData,
    stack: &ItemStack,
    variants: &Variants,
    [variant, sound, collar]: [&str; 3],
    set_collar: fn(&mut SynchedData, i32),
) {
    if let Some(id) = reference(stack, variant) {
        variants.set_variant_id(data, id);
    }
    if let Some(id) = reference(stack, sound) {
        variants.set_sound_id(data, id);
    }
    if let Some(color) = enum_index(stack, collar) {
        set_collar(data, color);
    }
}

pub fn apply_stack_components(entity: &mut Entity, stack: &ItemStack) {
    let Behavior::Mob(mob) = &entity.behavior else {
        return;
    };
    let MobKind::Fauna(fauna) = &mob.kind else {
        return;
    };
    let data = &mut entity.data;
    match fauna {
        Fauna::Wolf(_) => apply_collared(
            data,
            stack,
            &wolf::VARIANTS,
            WOLF_COMPONENTS,
            wolf::set_collar_color,
        ),
        Fauna::Cat(_) => apply_collared(
            data,
            stack,
            &cat::VARIANTS,
            CAT_COMPONENTS,
            cat::set_collar_color,
        ),
        Fauna::Fox(_) => {
            if let Some(variant) = enum_index(stack, FOX_VARIANT) {
                fox::set_variant(data, variant);
            }
        }
        Fauna::Parrot(_) => {
            if let Some(variant) = enum_index(stack, PARROT_VARIANT) {
                parrot::set_variant(data, variant);
            }
        }
        Fauna::Bee(_)
        | Fauna::Turtle(_)
        | Fauna::Ocelot(_)
        | Fauna::PolarBear(_)
        | Fauna::Panda(_) => {}
    }
}
