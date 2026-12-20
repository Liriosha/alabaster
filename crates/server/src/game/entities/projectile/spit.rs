use calcite_physics::HitResult;

use super::flight::{self, Airspace, Candidate, Party};
use super::{Landing, collision_context, state};
use crate::game::entities::entity::Entity;
use crate::game::entities::members::Member;
use crate::game::entities::shot;
use crate::game::entities::tick::Effect;
use crate::physics::Aabb;
use crate::world::Level;

pub const GRAVITY: f64 = 0.06;
const AIR_DRAG: f32 = 0.99;

fn touches_air(level: &Level, area: &Aabb) -> bool {
    let low = area.min.map(|value| value.floor() as i32);
    let high = area.max.map(|value| value.floor() as i32);
    (low[1]..=high[1]).any(|y| {
        (low[2]..=high[2]).any(|z| (low[0]..=high[0]).any(|x| level.block([x, y, z]).is_air()))
    })
}

pub struct SpitTick<T> {
    pub landing: Option<Landing<T>>,
    pub discard: bool,
}

pub fn tick<A: Airspace<Target = Member>>(
    entity: &mut Entity,
    airspace: &A,
    owner: Option<&Party<Member>>,
    effects: &mut Vec<Effect>,
) -> SpitTick<Member> {
    if !state(entity).has_been_shot {
        let owner = state(entity).owner;
        effects.push(shot(entity, owner));
        state(entity).has_been_shot = true;
    }
    if !state(entity).left_owner {
        let left = flight::left_party(owner, &entity.bounding_box(), entity.body.delta);
        state(entity).left_owner = left;
    }
    entity.base_tick(airspace.level(), effects);
    let (position, movement) = (entity.body.position, entity.body.delta);
    let left_owner = state(entity).left_owner;
    let owner_root = owner.map(|party| party.root);
    let can_hit = |candidate: &Candidate<A::Target>| {
        left_owner || owner_root.is_none_or(|root| root != candidate.root)
    };
    let context = collision_context(entity);
    let hit = flight::hit_on_move(
        airspace,
        (position, movement),
        &entity.bounding_box(),
        flight::margin(entity.tick_count),
        &context,
        can_hit,
    );
    let deflection = match &hit {
        HitResult::Entity(struck) => super::deflected(entity, &struck.entity),
        _ => None,
    };
    let next = [0, 1, 2].map(|axis| position[axis] + movement[axis]);
    entity.body.rotation = flight::turned(entity.body.rotation, entity.body.delta);
    let discard = !touches_air(airspace.level(), &entity.bounding_box()) || entity.in_water();
    if !discard {
        entity.body.delta = movement.map(|axis| axis * f64::from(AIR_DRAG));
        let gravity = entity.gravity(GRAVITY);
        entity.apply_gravity(gravity);
        entity.body.position = next;
    }
    let landed = deflection.is_none() && flight::lands(&hit, airspace.level());
    effects.extend(deflection.into_iter().flatten());
    let landing = landed.then_some(Landing {
        hit,
        from: position,
    });
    SpitTick { landing, discard }
}
