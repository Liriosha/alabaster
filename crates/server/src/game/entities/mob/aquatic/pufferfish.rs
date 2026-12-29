use calcite_ai::{PufferView, body_box, boxes_intersect};
use calcite_data::entity_data_ids::PUFFERFISH_PUFF_STATE;
use calcite_nbt::{Compound, Tag};
use calcite_protocol::play::EntityValue;

use super::super::hurt::in_entity_tag;
use super::super::living::{health, no_ai};
use super::super::view::MobCtx;
use super::super::voice::{sound_effect, sound_id};
use super::super::{MobKind, mob_mut, state};
use super::Aquatic;
use super::fish::{Fish, FishKind};
use crate::game::entities::Entities;
use crate::game::entities::data::SynchedData;
use crate::game::entities::entity::{Behavior, Entity};
use crate::game::entities::resize::refit;
use crate::game::entities::tick::Effect;
use crate::physics::Aabb;
use crate::world::Level;

const PUFF_STATE: &str = "PuffState";
const SMALL: i32 = 0;
const MID: i32 = 1;
const FULL: i32 = 2;
const SMALL_SCALE: f32 = 0.5;
const MID_SCALE: f32 = 0.7;
const FULL_SCALE: f32 = 1.0;
const FULL_AFTER: i32 = 40;
const MID_AFTER: i32 = 60;
const SMALL_AFTER: i32 = 100;
const SCARE_REACH: [f64; 3] = [2.0; 3];
const TOUCH_REACH: [f64; 3] = [0.3; 3];
const NOT_SCARY: &str = "minecraft:not_scary_for_pufferfish";
const BLOW_UP: &str = "minecraft:entity.puffer_fish.blow_up";
const BLOW_OUT: &str = "minecraft:entity.puffer_fish.blow_out";

#[derive(Default)]
pub struct Puffing {
    pub inflate_counter: i32,
    pub deflate_timer: i32,
}

pub fn puff_state(data: &SynchedData) -> i32 {
    data.int(PUFFERFISH_PUFF_STATE)
}

fn set_puff_state(data: &mut SynchedData, state: i32) {
    data.set(PUFFERFISH_PUFF_STATE, EntityValue::Int(state));
}

pub fn scale(data: &SynchedData) -> f32 {
    match puff_state(data) {
        SMALL => SMALL_SCALE,
        MID => MID_SCALE,
        _ => FULL_SCALE,
    }
}

pub fn save(data: &SynchedData, put: &mut impl FnMut(&str, Tag)) {
    put(PUFF_STATE, Tag::Int(puff_state(data)));
}

pub fn load(tag: &Compound, data: &mut SynchedData) {
    set_puff_state(data, tag.int(PUFF_STATE).unwrap_or(SMALL).min(FULL));
}

fn puffer(entity: &Entity) -> Option<&Fish> {
    match &state(entity)?.kind {
        MobKind::Aquatic(Aquatic::Fish(fish)) if fish.kind == FishKind::Pufferfish => Some(fish),
        _ => None,
    }
}

pub fn is_pufferfish(entity: &Entity) -> bool {
    puffer(entity).is_some()
}

fn next_state(puffing: &mut Puffing, state: i32) -> Option<(i32, &'static str)> {
    if puffing.inflate_counter > 0 {
        let next = match state {
            SMALL => Some((MID, BLOW_UP)),
            MID if puffing.inflate_counter > FULL_AFTER => Some((FULL, BLOW_UP)),
            _ => None,
        };
        puffing.inflate_counter += 1;
        return next;
    }
    if state == SMALL {
        return None;
    }
    let next = match state {
        FULL if puffing.deflate_timer > MID_AFTER => Some((MID, BLOW_OUT)),
        MID if puffing.deflate_timer > SMALL_AFTER => Some((SMALL, BLOW_OUT)),
        _ => None,
    };
    puffing.deflate_timer += 1;
    next
}

pub fn tick_start(entity: &mut Entity, level: &Level, effects: &mut Vec<Effect>) {
    let alive = !entity.removed && health(&entity.data) > 0.0;
    if puffer(entity).is_none() || !alive || no_ai(&entity.data) {
        return;
    }
    let state = puff_state(&entity.data);
    let MobKind::Aquatic(Aquatic::Fish(fish)) = &mut mob_mut(&mut entity.behavior).kind else {
        return;
    };
    let Some((next, sound)) = next_state(&mut fish.puffing, state) else {
        return;
    };
    let position = entity.body.position;
    let Entity {
        data,
        random,
        behavior,
        ..
    } = entity;
    let voicing = mob_mut(behavior).voicing();
    effects.extend(sound_effect(
        data,
        random,
        position,
        sound_id(sound),
        &voicing,
    ));
    let old = entity.size();
    set_puff_state(&mut entity.data, next);
    refit(entity, level, old);
}

fn scary(kind: usize, alive: bool, spectator: bool) -> bool {
    alive && !spectator && !in_entity_tag(kind, NOT_SCARY)
}

pub fn touch_mobs(entity: &Entity, store: &Entities, effects: &mut Vec<Effect>) {
    let alive = !entity.removed && health(&entity.data) > 0.0;
    if puffer(entity).is_none() || !alive || puff_state(&entity.data) <= SMALL {
        return;
    }
    let area = entity.bounding_box().inflate(TOUCH_REACH);
    for id in store.search(&area) {
        let Some(other) = store
            .get(id)
            .filter(|other| matches!(&other.behavior, Behavior::Mob(mob) if mob.kind.is_mob()))
        else {
            continue;
        };
        if scary(other.kind, health(&other.data) > 0.0, false) {
            effects.push(Effect::PufferSting(id));
        }
    }
}

impl PufferView for MobCtx<'_> {
    fn scared(&self) -> bool {
        let area = self.nearby_box(SCARE_REACH);
        let bounds = [area.min, area.max];
        let player_scared = self.players.iter().any(|player| {
            !player.creative
                && player.seen_by_anyone
                && player.glimpse.id != self.id
                && boxes_intersect(
                    body_box(player.glimpse.position, player.glimpse.size),
                    bounds,
                )
        });
        player_scared
            || self.store.search(&area).into_iter().any(|id| {
                self.store
                    .get(id)
                    .is_some_and(|other| scary_living(other, &area))
            })
    }

    fn set_puffing(&mut self, puffing: bool) {
        let Some(Aquatic::Fish(fish)) = self.aquatic.as_deref_mut() else {
            return;
        };
        if puffing {
            fish.puffing = Puffing {
                inflate_counter: 1,
                deflate_timer: 0,
            };
        } else {
            fish.puffing.inflate_counter = 0;
        }
    }
}

fn scary_living(other: &Entity, area: &Aabb) -> bool {
    matches!(other.behavior, Behavior::Mob(_))
        && other.bounding_box().intersects(area)
        && scary(
            other.kind,
            super::super::hostility::seen_by_anyone(other),
            false,
        )
}
