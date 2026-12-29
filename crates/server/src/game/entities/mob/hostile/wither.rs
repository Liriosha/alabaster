use calcite_ai::{
    HurtByTargetGoal, LookAtPlayerGoal, MoveStyle, NearestAttackableTargetGoal, Prey,
    RandomLookAroundGoal, RangedAttackGoal, WaterAvoidingRandomFlyingGoal, WitherDoNothingGoal,
};
use calcite_data::entity_data_ids::{
    WITHER_BOSS_DATA_ID_INV, WITHER_BOSS_DATA_TARGET_A, WITHER_BOSS_DATA_TARGET_B,
    WITHER_BOSS_DATA_TARGET_C,
};
use calcite_nbt::{Compound, Tag};
use calcite_pathfinding::NavigationKind;
use calcite_protocol::play::EntityValue;

use super::super::navigation::Navigation;
use super::super::voice::{Voice, sound_id};
use super::super::{MobKind, MobState, living, state};
use super::Hostile;
use crate::game::entities::data::SynchedData;
use crate::game::entities::entity::{Behavior, Entity, insecure_uuid};
use crate::game::scoreboard::Team;
use crate::world::boss_event::{BossEvent, DARKEN_SCREEN};

pub const WITHER: &str = "minecraft:wither";
pub const EXPERIENCE: i32 = 50;
pub const WITHER_FRIENDS: &str = "minecraft:wither_friends";
pub const INVULNERABLE_TICKS: i32 = 220;
pub const TARGETS: [u8; 3] = [
    WITHER_BOSS_DATA_TARGET_A,
    WITHER_BOSS_DATA_TARGET_B,
    WITHER_BOSS_DATA_TARGET_C,
];
const INVUL: &str = "Invul";
const PURPLE: i32 = 5;
const PROGRESS_OVERLAY: i32 = 0;
const FLYING_MAX_TURN: i32 = 10;
const ATTACK_SPEED: f64 = 1.0;
const ATTACK_INTERVAL: i32 = 40;
const ATTACK_RADIUS: f32 = 20.0;
const FLYING_SPEED: f64 = 1.0;
const LOOK_DISTANCE: f32 = 8.0;
const NO_INTERVAL: i32 = 0;
const INVULNERABLE_HEALTH_SHARE: f32 = 3.0;

pub struct Wither {
    pub next_head_update: [i32; 2],
    pub idle_head_updates: [i32; 2],
    pub destroy_blocks_tick: i32,
    pub bar: BossEvent,
}

impl Default for Wither {
    fn default() -> Wither {
        Wither {
            next_head_update: [0; 2],
            idle_head_updates: [0; 2],
            destroy_blocks_tick: 0,
            bar: boss_event(0, Tag::String(String::new())),
        }
    }
}

impl Wither {
    pub fn voice(&self, voice: Voice) -> Option<u32> {
        let name = match voice {
            Voice::Ambient => "minecraft:entity.wither.ambient",
            Voice::Hurt => "minecraft:entity.wither.hurt",
            Voice::Death => "minecraft:entity.wither.death",
            Voice::Step | Voice::Eat => return None,
        };
        Some(sound_id(name))
    }

    pub fn save(&self, data: &SynchedData, put: &mut impl FnMut(&str, Tag)) {
        put(INVUL, Tag::Int(invulnerable_ticks(data)));
    }

    pub fn load(&mut self, tag: &Compound, data: &mut SynchedData) {
        data.set(
            WITHER_BOSS_DATA_ID_INV,
            EntityValue::Int(tag.int(INVUL).unwrap_or(0)),
        );
    }
}

fn boss_event(uuid: u128, name: Tag) -> BossEvent {
    BossEvent::new(uuid, name, PURPLE, PROGRESS_OVERLAY, DARKEN_SCREEN)
}

pub fn invulnerable_ticks(data: &SynchedData) -> i32 {
    data.int(WITHER_BOSS_DATA_ID_INV)
}

pub fn powered(data: &SynchedData, max_health: f32) -> bool {
    living::health(data) <= max_health / 2.0
}

pub fn wither_of(entity: &Entity) -> Option<&Wither> {
    match &state(entity)?.kind {
        MobKind::Hostile(Hostile::Wither(wither)) => Some(wither),
        _ => None,
    }
}

pub fn wither_of_mut(entity: &mut Entity) -> Option<&mut Wither> {
    match &mut entity.behavior {
        Behavior::Mob(mob) => match &mut mob.kind {
            MobKind::Hostile(Hostile::Wither(wither)) => Some(wither),
            _ => None,
        },
        _ => None,
    }
}

pub fn is_wither(entity: &Entity) -> bool {
    wither_of(entity).is_some()
}

pub fn constructed(entity: &mut Entity) {
    if wither_of(entity).is_none() {
        return;
    }
    let uuid = insecure_uuid(&mut entity.random);
    let name = entity.display_name(None);
    if let Some(wither) = wither_of_mut(entity) {
        wither.bar = boss_event(uuid, name);
    }
}

pub fn refresh_boss_name<'t>(
    entity: &mut Entity,
    team: impl FnOnce(u128) -> Option<&'t Team>,
) -> Option<Vec<u8>> {
    wither_of(entity)?;
    let name = entity.display_name(team(entity.uuid));
    wither_of_mut(entity)?.bar.set_name(name)
}

pub fn boss_bar_name(entity: &Entity) -> Option<Tag> {
    wither_of(entity).map(|wither| wither.bar.name().clone())
}

pub fn renamed_boss_bar(entity: &Entity, before: Option<Tag>) -> Option<Vec<u8>> {
    let wither = wither_of(entity)?;
    (before? != *wither.bar.name()).then(|| wither.bar.name_packet())
}

pub fn boss_bar(entity: &Entity) -> Option<u128> {
    wither_of(entity).map(|wither| wither.bar.uuid())
}

pub fn boss_bar_added(entity: &Entity) -> Option<Vec<u8>> {
    wither_of(entity).map(|wither| wither.bar.add_packet())
}

pub fn make_invulnerable(entity: &mut Entity) {
    let Entity { data, behavior, .. } = entity;
    let Behavior::Mob(mob) = behavior else {
        return;
    };
    let MobKind::Hostile(Hostile::Wither(wither)) = &mut mob.kind else {
        return;
    };
    data.set(
        WITHER_BOSS_DATA_ID_INV,
        EntityValue::Int(INVULNERABLE_TICKS),
    );
    wither.bar.set_progress(0.0);
    let max = mob.living.max_health();
    living::set_health(data, &mob.living, max / INVULNERABLE_HEALTH_SHARE);
}

pub fn register_goals(mob: &mut MobState) {
    mob.controls.movement.style = MoveStyle::Flying {
        max_turn: FLYING_MAX_TURN,
        hovers_in_place: false,
    };
    mob.navigation = Navigation::of(NavigationKind::Flying, &mob.living);
    mob.navigation.path.set_can_open_doors(false);
    mob.navigation.path.set_can_float(true);
    let goals = &mut mob.selectors.goals;
    goals.add_goal(0, Box::new(WitherDoNothingGoal));
    goals.add_goal(
        2,
        Box::new(RangedAttackGoal::new(
            ATTACK_SPEED,
            ATTACK_INTERVAL,
            ATTACK_RADIUS,
        )),
    );
    goals.add_goal(
        5,
        Box::new(WaterAvoidingRandomFlyingGoal::new(FLYING_SPEED)),
    );
    goals.add_goal(6, Box::new(LookAtPlayerGoal::new(LOOK_DISTANCE)));
    goals.add_goal(7, Box::new(RandomLookAroundGoal::default()));
    let targets = &mut mob.selectors.targets;
    targets.add_goal(1, Box::new(HurtByTargetGoal::new()));
    targets.add_goal(
        2,
        Box::new(NearestAttackableTargetGoal::with(
            Prey::LivingExcept(WITHER_FRIENDS),
            NO_INTERVAL,
            false,
            None,
        )),
    );
}
