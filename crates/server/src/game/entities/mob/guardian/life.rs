use calcite_ai::PlayerGlimpse;
use calcite_data::damage_tags::AVOIDS_GUARDIAN_THORNS;
use calcite_data::damage_type_ids::THORNS;
use calcite_random::RandomSource;

use super::super::tick::alive;
use super::super::{MobKind, state};
use super::{Guardian, active_attack_target, moving};
use crate::game::entities::Entities;
use crate::game::entities::entity::{Behavior, Entity};
use crate::game::entities::tick::Effect;
use crate::game::play::DamageSource;
use crate::game::play::body::{Physique, Place};

const MAX_AIR: i32 = 300;
const FLOP_SPREAD: f32 = 0.4;
const FLOP_LIFT: f64 = 0.5;
const FULL_TURN: f32 = 360.0;
const WATER_PUSH: f32 = 0.1;
const WATER_SPEED_KEPT: f64 = 0.9;
const IDLE_SINK: f64 = 0.005;
pub const THORNS_DAMAGE: f32 = 2.0;
const CURSE_INTERVAL: i32 = 1200;
const HOME_RADIUS: i32 = 16;

fn guardian(entity: &Entity) -> Option<&Guardian> {
    match state(entity).map(|mob| &mob.kind) {
        Some(MobKind::Guardian(guardian)) => Some(guardian),
        _ => None,
    }
}

pub fn ai_step_start(entity: &mut Entity) {
    if guardian(entity).is_none() || !alive(entity) {
        return;
    }
    if entity.in_water() {
        entity.data.set_air(MAX_AIR);
    } else if entity.body.on_ground {
        let random = &mut entity.random;
        let dx = (random.next_float() * 2.0 - 1.0) * FLOP_SPREAD;
        let dz = (random.next_float() * 2.0 - 1.0) * FLOP_SPREAD;
        let yaw = random.next_float() * FULL_TURN;
        let body = &mut entity.body;
        body.delta = [
            body.delta[0] + f64::from(dx),
            body.delta[1] + FLOP_LIFT,
            body.delta[2] + f64::from(dz),
        ];
        body.rotation[0] = yaw;
        body.on_ground = false;
        body.needs_sync = true;
    }
    if active_attack_target(&entity.data) != 0 {
        entity.body.rotation[0] = entity.body.head;
    }
}

pub fn travel(
    entity: &mut Entity,
    around: (&Entities, &[PlayerGlimpse]),
    place: &Place,
    physique: &Physique,
    input: [f32; 3],
) -> bool {
    if guardian(entity).is_none() || !entity.in_water() {
        return false;
    }
    let idle = !moving(&entity.data)
        && super::super::hostility::checked_target(entity, around, place.world.difficulty)
            .is_none();
    let body = &mut entity.body;
    body.move_relative(WATER_PUSH, input);
    let delta = body.delta;
    body.move_by(place, physique, delta);
    body.delta = body.delta.map(|axis| axis * WATER_SPEED_KEPT);
    if idle {
        body.delta[1] -= IDLE_SINK;
    }
    true
}

pub fn thorns_target(entity: &Entity, source: &DamageSource) -> Option<i32> {
    guardian(entity)?;
    let direct = source
        .direct
        .as_ref()
        .filter(|direct| direct.mob || direct.player)?;
    let spared =
        moving(&entity.data) || source.is(AVOIDS_GUARDIAN_THORNS) || source.kind == THORNS.get();
    (!spared).then_some(direct.entity_id)
}

pub fn hurt_by(entity: &mut Entity, source: &DamageSource, effects: &mut Vec<Effect>) {
    if let Some(attacker) = thorns_target(entity, source) {
        effects.push(Effect::Thorns(attacker));
    }
    if let Behavior::Mob(mob) = &mut entity.behavior
        && let MobKind::Guardian(guardian) = &mut mob.kind
    {
        guardian.stroll_triggered = true;
    }
}

pub fn curse(guardian: &Guardian, tick_count: i32, id: i32) -> bool {
    guardian.elder && tick_count.wrapping_add(id) % CURSE_INTERVAL == 0
}

pub fn home_radius() -> i32 {
    HOME_RADIUS
}
