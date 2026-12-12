use calcite_ai::{BeeView, LookStyle};
use calcite_data::damage_type_ids::{DROWN, GENERIC};
use calcite_random::{LegacyRandom, RandomSource};

use super::super::super::hurt::{Place as HurtPlace, hurt};
use super::super::super::living::health;
use super::super::super::view::MobCtx;
use super::super::super::{MobKind, mob_mut, state};
use super::super::Fauna;
use super::super::temper::update_anger;
use super::{Bee, FLAG_HAS_NECTAR, FLAG_HAS_STUNG, FLAG_ROLL, flag, set_flag};
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::play::DamageSource;

const DROWN_AFTER: i32 = 20;
const DROWN_DAMAGE: f32 = 1.0;
const STING_DEATH_COUNTDOWN: i32 = 1200;
const STING_DEATH_CHECK: i32 = 5;
const HIVE_VALIDATION_INTERVAL: i32 = 20;
const ROLL_DISTANCE_SQR: f64 = 4.0;
const MAX_CROPS_GROWABLE: i32 = 10;
const DRIP_CHANCE: f32 = 0.05;

pub(super) fn bee_mut(entity: &mut Entity) -> Option<&mut Bee> {
    match &mut mob_mut(&mut entity.behavior).kind {
        MobKind::Fauna(Fauna::Bee(bee)) => Some(bee),
        _ => None,
    }
}

pub fn mind(entity: &Entity) -> Option<&calcite_ai::BeeMind> {
    match &state(entity)?.kind {
        MobKind::Fauna(Fauna::Bee(bee)) => Some(&bee.mind),
        _ => None,
    }
}

pub fn is_bee(entity: &Entity) -> bool {
    matches!(
        state(entity).map(|mob| &mob.kind),
        Some(MobKind::Fauna(Fauna::Bee(_)))
    )
}

pub fn custom_server_ai_step(ctx: &mut MobCtx<'_>) {
    let stung = ctx.has_stung();
    let nectar = ctx.has_nectar();
    let in_water = ctx.me.in_water;
    let Some(bee) = ctx.bee.as_deref_mut() else {
        return;
    };
    bee.under_water_ticks = if in_water {
        bee.under_water_ticks + 1
    } else {
        0
    };
    bee.drowning = bee.under_water_ticks > DROWN_AFTER;
    if stung {
        bee.time_since_sting += 1;
        let ticks = bee.time_since_sting;
        bee.dying = ticks % STING_DEATH_CHECK == 0
            && ctx
                .random
                .next_int_bounded((STING_DEATH_COUNTDOWN - ticks).clamp(1, STING_DEATH_COUNTDOWN))
                == 0;
    }
    if !nectar {
        bee.ticks_without_nectar += 1;
    }
    update_anger(ctx, false);
    let angry = ctx.angry();
    let pollinating = ctx.bee().pollinating;
    ctx.controls.look.style = LookStyle::Bee { angry, pollinating };
}

pub fn after_think(entity: &mut Entity, place: &HurtPlace, effects: &mut Vec<Effect>) {
    if let Some(entering) = super::hive::enter_hive(entity) {
        effects.push(entering);
        return;
    }
    let Some(bee) = bee_mut(entity) else {
        return;
    };
    let drowning = std::mem::take(&mut bee.mind.drowning);
    let dying = std::mem::take(&mut bee.mind.dying);
    if drowning {
        hurt(
            entity,
            &DamageSource::of(DROWN.get()),
            DROWN_DAMAGE,
            place,
            effects,
        );
    }
    if dying {
        let amount = health(&entity.data);
        hurt(
            entity,
            &DamageSource::of(GENERIC.get()),
            amount,
            place,
            effects,
        );
    }
}

pub struct Moment {
    pub tick_count: i32,
    pub angry: bool,
    pub target_distance_sqr: Option<f64>,
    pub hive_valid: bool,
}

pub fn ai_step(entity: &mut Entity, moment: &Moment) {
    let stung = flag(&entity.data, FLAG_HAS_STUNG);
    let close = moment
        .target_distance_sqr
        .is_some_and(|distance| distance < ROLL_DISTANCE_SQR);
    set_flag(&mut entity.data, FLAG_ROLL, moment.angry && !stung && close);
    let Some(bee) = bee_mut(entity) else {
        return;
    };
    bee.mind.count_down();
    if moment.tick_count % HIVE_VALIDATION_INTERVAL == 0 && !moment.hive_valid {
        bee.mind.hive_pos = None;
    }
}

pub fn nectar_drips(entity: &mut Entity, level_random: &mut LegacyRandom) {
    let Some(crops) = bee_mut(entity).map(|bee| bee.mind.crops_grown_since_pollination) else {
        return;
    };
    if !flag(&entity.data, FLAG_HAS_NECTAR)
        || crops >= MAX_CROPS_GROWABLE
        || entity.random.next_float() >= DRIP_CHANCE
    {
        return;
    }
    let mut drop = 0;
    while drop < entity.random.next_int_bounded(2) + 1 {
        level_random.next_double();
        level_random.next_double();
        drop += 1;
    }
}
