use calcite_ai::brain::keys::LIKED_NOTEBLOCK;
use calcite_ai::brain::mobs::allay::{MAX_NOTEBLOCK_DISTANCE, close_enough, hear_noteblock};
use calcite_data::GameEvent;

use super::hostile::Hostile;
use super::living::no_ai;
use super::{MobKind, mob_mut};
use crate::game::blocks::vibration_packet;
use crate::game::entities::entity::Entity;
use crate::game::entities::listening::{listener_offset, listener_position};
use crate::game::entities::tick::Effect;
use crate::world::Level;
use crate::world::game_events::{
    Posted, VibrationInfo, Vibrations, avoided_vibration, containing, valid_vibration_for,
};
use crate::world::interaction::{Destination, VibrationParticle};

const ALLAY_CAN_LISTEN: &str = "minecraft:allay_can_listen";
const NOTE_BLOCK_PLAY: &str = "minecraft:note_block_play";

fn distance_between(from: [f64; 3], to: [f64; 3]) -> f64 {
    (0..3)
        .map(|axis| (from[axis] - to[axis]).powi(2))
        .sum::<f64>()
        .sqrt()
}

fn vibrations_mut(entity: &mut Entity) -> Option<&mut Vibrations> {
    match &mut mob_mut(&mut entity.behavior).kind {
        MobKind::Allay(allay) => Some(&mut allay.vibrations),
        MobKind::Hostile(Hostile::Warden(warden)) => Some(&mut warden.vibrations),
        _ => None,
    }
}

fn busy(entity: &mut Entity) -> bool {
    vibrations_mut(entity).is_none_or(|vibrations| vibrations.current.is_some())
}

pub struct Offer<'a> {
    pub posted: &'a Posted,
    pub listenable: &'static str,
    pub avoidable: bool,
}

pub fn offer(
    entity: &mut Entity,
    level: &Level,
    offer: &Offer,
    can_receive: impl FnOnce(&Entity) -> bool,
) -> Option<u128> {
    let posted = offer.posted;
    if busy(entity) {
        return None;
    }
    let avoided = avoided_vibration(offer.listenable, posted.event, &posted.context)
        .filter(|_| offer.avoidable);
    if !valid_vibration_for(offer.listenable, posted.event, &posted.context) {
        return avoided;
    }
    let destination = listener_position(entity);
    if !can_receive(entity) || level.vibration_occluded(posted.position, destination) {
        return avoided;
    }
    let distance = distance_between(posted.position, destination) as f32;
    let vibration = VibrationInfo {
        event: posted.event,
        distance,
        pos: posted.position,
        source: posted.context.source,
    };
    let tick = level.game_time();
    if let Some(vibrations) = vibrations_mut(entity) {
        vibrations.add_candidate(vibration, tick);
    }
    avoided
}

fn can_receive(entity: &Entity, level: &Level, pos: [i32; 3]) -> bool {
    if no_ai(&entity.data) {
        return false;
    }
    let memories = super::state(entity)
        .and_then(|mob| mob.thinker.as_deref())
        .map(|thinker| &thinker.mind.memories);
    let Some(liked) = memories.and_then(|memories| memories.get(LIKED_NOTEBLOCK)) else {
        return true;
    };
    close_enough(
        liked,
        &level.name,
        entity.body.block_position(),
        MAX_NOTEBLOCK_DISTANCE,
    ) && liked.pos == pos
}

pub fn hear_vibration(entity: &mut Entity, level: &Level, posted: &Posted) {
    if super::allay::allay_of(entity).is_none() {
        return;
    }
    let origin = containing(posted.position);
    offer(
        entity,
        level,
        &Offer {
            posted,
            listenable: ALLAY_CAN_LISTEN,
            avoidable: false,
        },
        |entity| can_receive(entity, level, origin),
    );
}

fn particle(entity: &Entity, position: [f64; 3], ticks: i32, reload: bool) -> Effect {
    let destination = Destination::Entity {
        id: entity.id,
        y_offset: listener_offset(entity),
    };
    let packet = vibration_packet(&VibrationParticle {
        position,
        destination,
        ticks,
        reload,
    });
    if reload {
        Effect::ReloadedVibration(packet, position)
    } else {
        Effect::Nearby(packet, position)
    }
}

pub fn keep_reloading_vibration(entity: &mut Entity) {
    if let Some(vibrations) = vibrations_mut(entity) {
        vibrations.reload_particle = true;
    }
}

pub fn tick_listener(
    entity: &mut Entity,
    level: &Level,
    effects: &mut Vec<Effect>,
) -> Option<VibrationInfo> {
    let time = level.game_time();
    let vibrations = vibrations_mut(entity)?;
    if vibrations.current.is_none()
        && let Some(chosen) = vibrations.chosen(time)
    {
        let ticks = chosen.distance.floor() as i32;
        vibrations.current = Some(chosen);
        vibrations.travel_ticks = ticks;
        vibrations.candidate = None;
        effects.push(particle(entity, chosen.pos, ticks, false));
    }
    advance(entity, effects)
}

fn advance(entity: &mut Entity, effects: &mut Vec<Effect>) -> Option<VibrationInfo> {
    let destination = listener_position(entity);
    let vibrations = vibrations_mut(entity)?;
    let current = vibrations.current?;
    let travel = vibrations.travel_ticks;
    let reload = std::mem::take(&mut vibrations.reload_particle);
    vibrations.travel_ticks = (travel - 1).max(0);
    let arrived = vibrations.travel_ticks <= 0;
    if arrived {
        vibrations.current = None;
    }
    if reload {
        let initial = current.distance.floor() as i32;
        let alpha = 1.0 - f64::from(travel) / f64::from(initial);
        let position = [0, 1, 2]
            .map(|axis| current.pos[axis] + alpha * (destination[axis] - current.pos[axis]));
        effects.push(particle(entity, position, travel, true));
    }
    arrived.then_some(current)
}

pub fn tick_vibrations(entity: &mut Entity, level: &Level, effects: &mut Vec<Effect>) {
    if !super::allay::is_allay(entity) {
        return;
    }
    let Some(arrived) = tick_listener(entity, level, effects) else {
        return;
    };
    if arrived.event == GameEvent::named(NOTE_BLOCK_PLAY)
        && let Some(thinker) = mob_mut(&mut entity.behavior).thinker.as_deref_mut()
    {
        hear_noteblock(&mut thinker.mind.memories, &level.name, arrived.origin());
    }
}
