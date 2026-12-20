use calcite_data::entity_type_id;
use calcite_items::Value;

use super::ProjectileState;
use crate::game::entities::mob::CHICKEN_VARIANTS;
use crate::game::entities::resize::fudge_position_after_size_change;
use crate::game::entities::{Behavior, Entity, create_entity};
use crate::physics::Dimensions;
use crate::world::Level;

const CHICKEN: &str = "minecraft:chicken";
const CHICKEN_VARIANT: &str = "minecraft:chicken/variant";
const BABY_AGE: i32 = -24000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hatch {
    pub count: i32,
    pub position: [f64; 3],
    pub y_rot: f32,
    pub variant: Option<u32>,
}

pub fn variant_of(projectile: &ProjectileState) -> Option<u32> {
    match projectile
        .item
        .as_ref()
        .and_then(|item| item.component(CHICKEN_VARIANT))
    {
        Some(Value::Reference(id)) => Some(*id),
        _ => None,
    }
}

fn hatchling(id: i32, hatch: &Hatch) -> Option<Entity> {
    let kind = entity_type_id(CHICKEN)?;
    let mut chick = create_entity(kind, id)?;
    let Entity { behavior, data, .. } = &mut chick;
    if let Behavior::Mob(mob) = behavior
        && let Some(ageable) = mob.kind.ageable_mut()
    {
        ageable.set_age(data, BABY_AGE);
    }
    chick.body.position = hatch.position;
    chick.body.rotation = [hatch.y_rot, 0.0];
    if let Some(variant) = hatch.variant {
        CHICKEN_VARIANTS.set_variant_id(&mut chick.data, variant);
    }
    Some(chick)
}

const ZERO_SIZED: Dimensions = Dimensions {
    width: 0.0,
    height: 0.0,
    eye_height: 0.0,
};

fn grown_from_nothing(level: &Level, chick: &mut Entity) -> bool {
    fudge_position_after_size_change(level, chick, ZERO_SIZED)
}

pub fn hatchlings(level: &Level, hatch: &Hatch, mut next_id: impl FnMut() -> i32) -> Vec<Entity> {
    let mut chicks = Vec::new();
    for _ in 0..hatch.count {
        let Some(mut chick) = hatchling(next_id(), hatch) else {
            continue;
        };
        if !grown_from_nothing(level, &mut chick) {
            break;
        }
        chicks.push(chick);
    }
    chicks
}
