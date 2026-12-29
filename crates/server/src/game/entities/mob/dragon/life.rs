use calcite_data::damage_tags::{IS_FALL, IS_FIRE};
use calcite_data::game_rule_ids::MOB_DROPS;
use calcite_data::tags;
use calcite_random::RandomSource;

use super::super::death::death_event;
use super::super::hurt::{FALL_DAMAGE_IMMUNE, Place, hurt_server, in_entity_tag};
use super::super::living::{health, set_health};
use super::super::mob_mut;
use super::{DragonAct, Part, Phase, Sighting, dragon_of, part_of};
use crate::game::entities::data::SILENT;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::play::DamageSource;

const DAMAGE_TYPES: &str = "minecraft:damage_type";
const ALWAYS_HURTS: &str = "minecraft:always_hurts_ender_dragons";
const MIN_DAMAGE: f32 = 0.01;
const SITTING_ALLOWANCE: f32 = 0.25;
const DYING_HEALTH: f32 = 1.0;
const FIRST_KILL_EXPERIENCE: i32 = 12000;
const REPEAT_KILL_EXPERIENCE: i32 = 500;
const BLAST_START: i32 = 180;
const DEATH_TICKS: i32 = 200;
const TRICKLE_START: i32 = 150;
const TRICKLE_INTERVAL: i32 = 5;
const TRICKLE_SHARE: f32 = 0.08;
const FINAL_SHARE: f32 = 0.2;
const DEATH_SOUND_EVENT: i32 = 1028;
const DEATH_RISE: f32 = 0.1;

pub struct Ending {
    pub mob_drops: bool,
    pub first_kill: bool,
}

impl Ending {
    pub fn of(place: &Place, entity: &Entity) -> Ending {
        let fight = place.world.levels[place.level].dragon_fight.as_ref();
        let attached = dragon_of(entity).is_some_and(|dragon| dragon.fight);
        Ending {
            mob_drops: place.world.rules.boolean(MOB_DROPS),
            first_kill: attached && fight.is_some_and(|fight| !fight.previously_killed()),
        }
    }
}

fn always_hurts(source: &DamageSource) -> bool {
    tags()
        .get(DAMAGE_TYPES, ALWAYS_HURTS)
        .is_some_and(|types| types.contains(&(source.kind as u32)))
}

fn part_refuses(entity: &Entity, source: &DamageSource) -> bool {
    source.is(IS_FIRE) && entity.fire_immune()
        || source.is(IS_FALL) && in_entity_tag(entity.kind, FALL_DAMAGE_IMMUNE)
}

pub fn hurt(
    entity: &mut Entity,
    source: &DamageSource,
    amount: f32,
    place: &Place,
    effects: &mut Vec<Effect>,
) -> bool {
    hurt_as(entity, Part::Body, source, amount, place, effects)
}

pub fn hurt_head(
    entity: &mut Entity,
    source: &DamageSource,
    amount: f32,
    place: &Place,
    effects: &mut Vec<Effect>,
) -> bool {
    hurt_as(entity, Part::Head, source, amount, place, effects)
}

pub fn hurt_part(
    entity: &mut Entity,
    part_id: i32,
    source: &DamageSource,
    amount: f32,
    place: &Place,
    effects: &mut Vec<Effect>,
) -> bool {
    let Some(part) = part_of(part_id, entity.id) else {
        return false;
    };
    !part_refuses(entity, source) && hurt_as(entity, part, source, amount, place, effects)
}

fn hurt_as(
    entity: &mut Entity,
    part: Part,
    source: &DamageSource,
    amount: f32,
    place: &Place,
    effects: &mut Vec<Effect>,
) -> bool {
    let Some(dragon) = dragon_of(entity) else {
        return false;
    };
    if dragon.phase() == Phase::Dying {
        return false;
    }
    let mut damage = super::sitting::on_hurt(dragon, source, amount, effects);
    if !part.full_damage() {
        damage = damage / 4.0 + damage.min(1.0);
    }
    if damage < MIN_DAMAGE {
        return false;
    }
    if !source
        .causing
        .as_ref()
        .is_some_and(|causing| causing.player)
        && !always_hurts(source)
    {
        return true;
    }
    let before = health(&entity.data);
    hurt_server(entity, source, damage, place, effects);
    let after = health(&entity.data);
    let Entity { data, behavior, .. } = entity;
    let mob = mob_mut(behavior);
    let max = mob.living.max_health();
    let super::super::MobKind::Hostile(super::super::hostile::Hostile::Dragon(dragon)) =
        &mut mob.kind
    else {
        return true;
    };
    if dragon.phase().sitting() {
        dragon.sitting_damage = dragon.sitting_damage + before - after;
        if dragon.sitting_damage > SITTING_ALLOWANCE * max {
            dragon.sitting_damage = 0.0;
            dragon.phases.set(Phase::Takeoff, data, effects);
        }
    }
    true
}

pub fn killing_blow(entity: &mut Entity, effects: &mut Vec<Effect>) -> bool {
    let Entity { data, behavior, .. } = entity;
    let mob = mob_mut(behavior);
    let living = &mob.living;
    let super::super::MobKind::Hostile(super::super::hostile::Hostile::Dragon(dragon)) =
        &mut mob.kind
    else {
        return false;
    };
    if !dragon.phase().sitting() {
        set_health(data, living, DYING_HEALTH);
        dragon.phases.set(Phase::Dying, data, effects);
    }
    true
}

pub fn refuses_knockback(entity: &Entity) -> bool {
    dragon_of(entity).is_some_and(|dragon| dragon.phase().sitting())
}

pub fn kill(entity: &mut Entity, place: &Place, effects: &mut Vec<Effect>) {
    effects.push(Effect::Die);
    effects.push(death_event(entity, None, place).0);
    if dragon_of(entity).is_some_and(|dragon| dragon.fight) {
        effects.push(seen(entity));
        effects.push(Effect::Dragon(DragonAct::Killed(entity.uuid)));
    }
}

pub fn seen(entity: &Entity) -> Effect {
    let max = super::super::state(entity).map_or(1.0, |mob| mob.living.max_health());
    let title = entity.custom_name.is_some().then(|| entity.title());
    Effect::Dragon(DragonAct::Seen(Box::new(Sighting {
        uuid: entity.uuid,
        progress: health(&entity.data) / max,
        title,
    })))
}

pub fn tick_death(entity: &mut Entity, ending: &Ending, effects: &mut Vec<Effect>) -> bool {
    let Some(dragon) = dragon_of(entity) else {
        return false;
    };
    let attached = dragon.fight;
    if attached {
        effects.push(seen(entity));
    }
    let Some(dragon) = super::dragon_of_mut(entity) else {
        return true;
    };
    dragon.death_time += 1;
    let time = dragon.death_time;
    if (BLAST_START..=DEATH_TICKS).contains(&time) {
        for _ in 0..3 {
            entity.random.next_float();
        }
    }
    let experience = if ending.first_kill {
        FIRST_KILL_EXPERIENCE
    } else {
        REPEAT_KILL_EXPERIENCE
    };
    let position = entity.body.position;
    if time > TRICKLE_START && time % TRICKLE_INTERVAL == 0 && ending.mob_drops {
        effects.push(Effect::Experience(
            (position, [0.0; 3]),
            (experience as f32 * TRICKLE_SHARE).floor() as i32,
        ));
    }
    if time == 1 && !entity.data.boolean(SILENT) {
        effects.push(Effect::GlobalLevelEvent(
            DEATH_SOUND_EVENT,
            entity.body.block_position(),
            0,
        ));
    }
    let rise = f64::from(DEATH_RISE);
    entity.body.position[1] += rise;
    if let Some(dragon) = super::dragon_of_mut(entity) {
        for part in &mut dragon.parts {
            part[1] += rise;
        }
    }
    if time >= DEATH_TICKS {
        let position = entity.body.position;
        if ending.mob_drops {
            effects.push(Effect::Experience(
                (position, [0.0; 3]),
                (experience as f32 * FINAL_SHARE).floor() as i32,
            ));
        }
        if attached {
            effects.push(Effect::Dragon(DragonAct::Killed(entity.uuid)));
        }
        effects.push(Effect::Die);
        entity.removed = true;
    }
    true
}
