use calcite_data::game_rule_ids::{MOB_GRIEFING, TNT_EXPLODES};

use super::super::mob_mut;
use super::super::tick::alive;
use super::super::voice::{sound_effect, sound_id};
use super::sulfur_life::{sulfur_of, sulfur_of_mut};
use crate::game::entities::data::SILENT;
use crate::game::entities::entity::Entity;
use crate::game::entities::game_event;
use crate::game::entities::leash::drop_leash;
use crate::game::entities::tick::Effect;
use crate::game::explosion::{Explosion, Interaction, Source};
use crate::world::World;
use crate::world::explosion::Calculator;
use crate::world::tnt::short_fuse;

const PRIMED_SOUND: &str = "minecraft:entity.tnt.primed";
const PRIME_FUSE: &str = "minecraft:prime_fuse";
const EXPLOSION_HEIGHT: f64 = 0.0625;

pub fn can_explode(entity: &Entity) -> bool {
    super::super::state(entity)
        .and_then(sulfur_of)
        .is_some_and(|sulfur| sulfur.can_explode(alive(entity)))
}

pub fn primed(entity: &Entity) -> bool {
    super::super::state(entity)
        .and_then(sulfur_of)
        .is_some_and(|sulfur| sulfur.primed())
}

pub fn invulnerable_to_piercing_weapon(entity: &Entity) -> bool {
    entity.invulnerable && !primed(entity)
}

pub fn prime(
    entity: &mut Entity,
    imminent: bool,
    tnt_explodes: bool,
    effects: &mut Vec<Effect>,
) -> bool {
    let living = alive(entity);
    let position = entity.body.position;
    let Entity {
        data,
        behavior,
        random,
        ..
    } = entity;
    let mob = mob_mut(behavior);
    let voicing = mob.voicing();
    let Some(sulfur) = sulfur_of_mut(mob) else {
        return false;
    };
    let Some(explosion) = sulfur.explosion else {
        return false;
    };
    if !living || !tnt_explodes || sulfur.primed() {
        return false;
    }
    let fuse = if imminent {
        short_fuse(explosion.fuse, random)
    } else {
        explosion.fuse
    };
    sulfur.set_fuse(data, fuse);
    entity.invulnerable = true;
    effects.extend(sound_effect(
        &entity.data,
        &mut entity.random,
        position,
        sound_id(PRIMED_SOUND),
        &voicing,
    ));
    effects.push(game_event(entity, PRIME_FUSE));
    true
}

pub fn tick_start(
    entity: &mut Entity,
    world: &World,
    level: usize,
    effects: &mut Vec<Effect>,
) -> bool {
    if tick_fuse(entity, world, effects) {
        return true;
    }
    if can_explode(entity) {
        let signal = world.levels[level].best_own_or_neighbor_signal(entity.body.block_position());
        if signal != 0 {
            prime(entity, false, world.rules.boolean(TNT_EXPLODES), effects);
        }
    }
    false
}

fn tick_fuse(entity: &mut Entity, world: &World, effects: &mut Vec<Effect>) -> bool {
    let Some(sulfur) = sulfur_of_mut(mob_mut(&mut entity.behavior)) else {
        return false;
    };
    if sulfur.fuse > 0 {
        sulfur.fuse -= 1;
    }
    let Some(explosion) = sulfur.explosion.filter(|_| sulfur.fuse == 0) else {
        return false;
    };
    effects.extend(drop_leash(entity, true, true).map(Effect::Unleashed));
    mob_mut(&mut entity.behavior).combat.dead = true;
    if world.rules.boolean(TNT_EXPLODES) {
        let [x, y, z] = entity.body.position;
        let height = f64::from(entity.size().height);
        let interaction = if world.rules.boolean(MOB_GRIEFING) {
            Interaction::Tnt
        } else {
            Interaction::Inert
        };
        effects.push(Effect::Explode(Box::new(Explosion {
            center: [x, y + height * EXPLOSION_HEIGHT, z],
            radius: explosion.power as f32,
            fire: explosion.causes_fire,
            interaction,
            calculator: if entity.portal_cooldown > 0 {
                Calculator::UsedPortal
            } else {
                Calculator::Default
            },
            source: Some(Source::of(entity)),
            owner: Some(entity.uuid),
            silent: entity.data.boolean(SILENT),
            damage: None,
            wind: None,
            shaped: None,
        })));
    }
    effects.push(Effect::Die);
    true
}
