use calcite_data::damage_tags::IS_PROJECTILE;
use calcite_data::entity_types;
use calcite_random::RandomSource;

use super::super::hurt::{Place, hurt_server, invulnerable_to};
use super::super::living::health;
use super::super::mob_mut;
use super::blink::Blink;
use crate::game::entities::data::SILENT;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::play::DamageSource;

const THROWN_POTIONS: [&str; 2] = ["minecraft:splash_potion", "minecraft:lingering_potion"];
const STAY_ONE_IN: i32 = 10;

fn blink<'a, 'p: 'a>(entity: &'a mut Entity, place: &Place<'p>) -> Blink<'a> {
    let size = entity.size();
    let alive = !entity.removed && health(&entity.data) > 0.0;
    let silent = entity.data.boolean(SILENT);
    let passenger = entity.vehicle.is_some();
    let Entity {
        id,
        uuid,
        body,
        random,
        behavior,
        ..
    } = entity;
    let mob = mob_mut(behavior);
    Blink {
        body,
        living: &mut mob.living,
        navigation: &mut mob.navigation,
        random,
        world: place.world,
        entities: place.store,
        level: place.level,
        size,
        id: *id,
        uuid: *uuid,
        silent,
        passenger,
        alive,
    }
}

fn thrown_potion(source: &DamageSource) -> bool {
    source
        .direct
        .as_ref()
        .is_some_and(|direct| THROWN_POTIONS.contains(&entity_types()[direct.kind].name))
}

pub fn hurt(
    entity: &mut Entity,
    source: &DamageSource,
    (amount, clean_water): (f32, bool),
    place: &Place,
    effects: &mut Vec<Effect>,
) -> bool {
    if invulnerable_to(entity, source, place) {
        return false;
    }
    if source.is(IS_PROJECTILE) && entity.vehicle.is_none() {
        blink(entity, place).repeatedly(effects);
        return false;
    }
    if thrown_potion(source) {
        let hurt = clean_water && hurt_server(entity, source, amount, place, effects);
        blink(entity, place).repeatedly(effects);
        return hurt;
    }
    let hurt = hurt_server(entity, source, amount, place, effects);
    if !source
        .causing
        .as_ref()
        .is_some_and(|causing| causing.living())
        && entity.random.next_int_bounded(STAY_ONE_IN) != 0
    {
        blink(entity, place).teleport(effects);
    }
    hurt
}
