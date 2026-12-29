use calcite_ai::{Controlled, Targeting};
use calcite_data::entity_data_ids::BAT_DATA_ID_FLAGS;
use calcite_java::mth::{atan2, floor, rad_to_deg, wrap_degrees};
use calcite_nbt::{Compound, Tag};
use calcite_protocol::play::EntityValue;
use calcite_random::RandomSource;
use calcite_worldgen::feature::LevelReader;

use super::view::MobCtx;
use super::voice::{Voice, sound_id};
use super::{MobKind, Place, invulnerable_to, state};
use crate::game::entities::data::{SILENT, SynchedData};
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::play::DamageSource;

pub const BAT: &str = "minecraft:bat";
pub const SOUND_VOLUME: f32 = 0.1;
pub const PITCH_SCALE: f32 = 0.95;
const SAVE_KEY: &str = "BatFlags";
const RESTING: u8 = 1;
const FLAP_TICKS: f32 = 10.0;
const WAKE_EVENT: i32 = 1025;
const WAKE_RANGE: f64 = 4.0;
const HEAD_TURN_ONE_IN: i32 = 200;
const HEAD_TURNS: i32 = 360;
const RETARGET_ONE_IN: i32 = 30;
const ARRIVED_DISTANCE: f64 = 2.0;
const SPREAD: i32 = 7;
const RISE_SPREAD: i32 = 6;
const RISE_OFFSET: f64 = 2.0;
const TARGET_LIFT: f64 = 0.1;
const HORIZONTAL_SPEED: f64 = 0.5;
const VERTICAL_SPEED: f32 = 0.7;
const STEERING: f32 = 0.1;
const FORWARD: f32 = 0.5;
const PERCH_ONE_IN: i32 = 100;
const RIGHT_ANGLE: f32 = 90.0;
const AWAKE_DRAG_Y: f64 = 0.6;

#[derive(Default)]
pub struct Bat {
    target: Option<[i32; 3]>,
}

pub fn constructed(data: &mut SynchedData) {
    set_resting(data, true);
}

pub fn resting(data: &SynchedData) -> bool {
    data.byte(BAT_DATA_ID_FLAGS) & RESTING != 0
}

fn flags_with(flags: u8, value: bool) -> u8 {
    if value {
        flags | RESTING
    } else {
        flags & !RESTING
    }
}

fn set_resting(data: &mut SynchedData, value: bool) {
    let flags = flags_with(data.byte(BAT_DATA_ID_FLAGS), value);
    data.set(BAT_DATA_ID_FLAGS, EntityValue::Byte(flags));
}

pub fn voice(voice: Voice) -> Option<u32> {
    match voice {
        Voice::Ambient => Some(sound_id("minecraft:entity.bat.ambient")),
        Voice::Hurt => Some(sound_id("minecraft:entity.bat.hurt")),
        Voice::Death => Some(sound_id("minecraft:entity.bat.death")),
        Voice::Eat | Voice::Step => None,
    }
}

pub fn ambient_voice(data: &SynchedData, random: &mut impl RandomSource) -> Option<u32> {
    if resting(data) && random.next_int_bounded(4) != 0 {
        return None;
    }
    voice(Voice::Ambient)
}

pub fn save(data: &SynchedData, put: &mut impl FnMut(&str, Tag)) {
    put(SAVE_KEY, Tag::Byte(data.byte(BAT_DATA_ID_FLAGS) as i8));
}

pub fn load(tag: &Compound, data: &mut SynchedData) {
    let flags = tag.byte(SAVE_KEY).unwrap_or(0) as u8;
    data.set(BAT_DATA_ID_FLAGS, EntityValue::Byte(flags));
}

pub fn is_bat(entity: &Entity) -> bool {
    matches!(state(entity).map(|mob| &mob.kind), Some(MobKind::Bat(_)))
}

pub fn flapping(entity: &Entity) -> bool {
    !resting(&entity.data) && entity.tick_count as f32 % FLAP_TICKS == 0.0
}

pub fn hurt_by(entity: &mut Entity, source: &DamageSource, place: &Place) {
    if is_bat(entity) && !invulnerable_to(entity, source, place) && resting(&entity.data) {
        set_resting(&mut entity.data, false);
    }
}

pub fn tick_end(entity: &mut Entity) {
    if !is_bat(entity) {
        return;
    }
    if resting(&entity.data) {
        entity.body.delta = [0.0; 3];
        let [x, y, z] = entity.body.position;
        let height = f64::from(entity.size().height);
        entity
            .body
            .set_position([x, f64::from(floor(y)) + 1.0 - height, z]);
    } else {
        entity.body.delta[1] *= AWAKE_DRAG_Y;
    }
}

fn signum(value: f64) -> f64 {
    if value == 0.0 || value.is_nan() {
        value
    } else {
        value.signum()
    }
}

fn wake(ctx: &mut MobCtx<'_>, block: [i32; 3]) {
    let flags = flags_with(ctx.data.byte(BAT_DATA_ID_FLAGS), false);
    ctx.synched
        .push((BAT_DATA_ID_FLAGS, EntityValue::Byte(flags)));
    if !ctx.data.boolean(SILENT) {
        ctx.effects.push(Effect::LevelEvent(WAKE_EVENT, block, 0));
    }
}

fn conducts(ctx: &MobCtx<'_>, block: [i32; 3], at: [i32; 3]) -> bool {
    let level = &ctx.me.world.levels[ctx.me.level];
    level.redstone_conductor(level.block(block), at)
}

fn rest(ctx: &mut MobCtx<'_>, block: [i32; 3], above: [i32; 3]) {
    if !conducts(ctx, above, block) {
        return wake(ctx, block);
    }
    if ctx.random.next_int_bounded(HEAD_TURN_ONE_IN) == 0 {
        ctx.me.body.head = ctx.random.next_int_bounded(HEAD_TURNS) as f32;
    }
    let position = ctx.me.body.position;
    if Targeting::non_combat()
        .range(WAKE_RANGE)
        .nearest_player(ctx, position, |_| true)
        .is_some()
    {
        wake(ctx, block);
    }
}

fn arrived(target: [i32; 3], position: [f64; 3]) -> bool {
    let distance: f64 = (0..3)
        .map(|axis| f64::from(target[axis]) + 0.5 - position[axis])
        .map(|delta| delta * delta)
        .sum();
    distance < ARRIVED_DISTANCE * ARRIVED_DISTANCE
}

fn next_target(ctx: &mut MobCtx<'_>) -> [i32; 3] {
    let [x, y, z] = ctx.me.body.position;
    let random = &mut *ctx.random;
    let nx =
        x + f64::from(random.next_int_bounded(SPREAD)) - f64::from(random.next_int_bounded(SPREAD));
    let ny = y + f64::from(random.next_int_bounded(RISE_SPREAD)) - RISE_OFFSET;
    let nz =
        z + f64::from(random.next_int_bounded(SPREAD)) - f64::from(random.next_int_bounded(SPREAD));
    [floor(nx), floor(ny), floor(nz)]
}

fn steer(axis: f64, speed: f64, current: f64) -> f64 {
    (signum(axis) * speed - current) * f64::from(STEERING)
}

fn fly(ctx: &mut MobCtx<'_>, above: [i32; 3]) {
    let level = &ctx.me.world.levels[ctx.me.level];
    let stale = ctx
        .bat
        .as_deref()
        .and_then(|bat| bat.target)
        .is_some_and(|target| !level.block(target).is_air() || target[1] <= level.min_y());
    if stale && let Some(bat) = ctx.bat.as_deref_mut() {
        bat.target = None;
    }
    let position = ctx.me.body.position;
    let current = ctx.bat.as_deref().and_then(|bat| bat.target);
    let retarget = match current {
        None => true,
        Some(target) => {
            ctx.random.next_int_bounded(RETARGET_ONE_IN) == 0 || arrived(target, position)
        }
    };
    let target = if retarget {
        next_target(ctx)
    } else {
        current.expect("a kept target exists")
    };
    if let Some(bat) = ctx.bat.as_deref_mut() {
        bat.target = Some(target);
    }
    let [x, y, z] = position;
    let dx = f64::from(target[0]) + 0.5 - x;
    let dy = f64::from(target[1]) + TARGET_LIFT - y;
    let dz = f64::from(target[2]) + 0.5 - z;
    let [mx, my, mz] = ctx.me.body.delta;
    let moved = [
        mx + steer(dx, HORIZONTAL_SPEED, mx),
        my + steer(dy, f64::from(VERTICAL_SPEED), my),
        mz + steer(dz, HORIZONTAL_SPEED, mz),
    ];
    ctx.me.body.delta = moved;
    let y_rot_d = rad_to_deg(atan2(moved[2], moved[0])) as f32 - RIGHT_ANGLE;
    let yaw = ctx.me.body.rotation[0];
    let turn = wrap_degrees(y_rot_d - yaw);
    ctx.me.living.zza = FORWARD;
    ctx.me.set_y_rot(yaw + turn);
    if ctx.random.next_int_bounded(PERCH_ONE_IN) == 0 && conducts(ctx, above, above) {
        let flags = flags_with(ctx.data.byte(BAT_DATA_ID_FLAGS), true);
        ctx.synched
            .push((BAT_DATA_ID_FLAGS, EntityValue::Byte(flags)));
    }
}

pub fn custom_server_ai_step(ctx: &mut MobCtx<'_>) {
    if ctx.bat.is_none() {
        return;
    }
    let block = ctx.me.body.position.map(floor);
    let above = [block[0], block[1] + 1, block[2]];
    if resting(ctx.data) {
        rest(ctx, block, above);
    } else {
        fly(ctx, above);
    }
}

pub fn walk_target_value(_level: &dyn crate::game::spawning::SpawnView, _block: [i32; 3]) -> f32 {
    0.0
}
