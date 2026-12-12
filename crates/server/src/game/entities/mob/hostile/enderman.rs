use calcite_ai::{
    EndermanFreezeWhenLookedAt, EndermanLeaveBlockGoal, EndermanLookForPlayerGoal,
    EndermanTakeBlockGoal, FloatGoal, HurtByTargetGoal, LookAtPlayerGoal, MeleeAttackGoal,
    NearestAttackableTargetGoal, Prey, RandomLookAroundGoal, RandomStrollGoal,
    ResetUniversalAngerTargetGoal,
};
use calcite_data::attribute_ids::MOVEMENT_SPEED;
use calcite_data::entity_data_ids::{
    ENDERMAN_DATA_CARRY_STATE, ENDERMAN_DATA_CREEPY, ENDERMAN_DATA_STARED_AT,
};
use calcite_data::{BlockState, data_serializers};
use calcite_nbt::{Compound, Tag};
use calcite_pathfinding::PathType;
use calcite_protocol::play::EntityValue;

use super::super::fauna::Anger;
use super::super::voice::{Voice, sound_id};
use super::super::{MobKind, MobState};
use super::Hostile;
use super::endermite::ENDERMITE;
use crate::game::entities::data::SynchedData;
use crate::game::entities::entity::{Behavior, Entity};
use crate::game::entities::states::{block_state, encode_state};
use crate::game::entities::tick::Effect;
use crate::game::play::attributes::Attributes;

pub const ENDERMAN: &str = "minecraft:enderman";
pub const CARRY_STATE: u8 = ENDERMAN_DATA_CARRY_STATE;
pub const CREEPY: u8 = ENDERMAN_DATA_CREEPY;
pub const STARED_AT: u8 = ENDERMAN_DATA_STARED_AT;
const CARRIED: &str = "carriedBlockState";
const ATTACKING: &str = "minecraft:attacking";
const ATTACKING_BONUS: f32 = 0.15;
const ADD_VALUE: u8 = 0;
const WATER_MALUS: f32 = -1.0;
const ATTACK_SPEED: f64 = 1.0;
const STROLL_SPEED: f64 = 1.0;
const STROLL_CHANCE: f32 = 0.0;
const LOOK_DISTANCE: f32 = 8.0;
const PREY: &[&str] = &[ENDERMITE];

#[derive(Default)]
pub struct Enderman {
    pub anger: Anger,
    pub mind: EndermanMind,
}

#[derive(Default)]
pub struct EndermanMind {
    pub target_change_time: i32,
}

impl Enderman {
    pub fn voice(&self, data: &SynchedData, voice: Voice) -> Option<u32> {
        let name = match voice {
            Voice::Ambient if data.boolean(CREEPY) => "minecraft:entity.enderman.scream",
            Voice::Ambient => "minecraft:entity.enderman.ambient",
            Voice::Hurt => "minecraft:entity.enderman.hurt",
            Voice::Death => "minecraft:entity.enderman.death",
            Voice::Step | Voice::Eat => return None,
        };
        Some(sound_id(name))
    }

    pub fn save(&self, data: &SynchedData, put: &mut impl FnMut(&str, Tag)) {
        if let Some(state) = carried(data) {
            put(CARRIED, encode_state(state));
        }
        self.anger.save_kept(put);
    }

    pub fn load(&mut self, tag: &Compound, data: &mut SynchedData) {
        let state = tag
            .get(CARRIED)
            .and_then(|tag| block_state(tag).into_result().ok())
            .filter(|state| !state.is_air());
        data.set(CARRY_STATE, carried_value(state));
        self.anger.load_kept(tag);
    }
}

pub fn walk_target_value(_: &dyn crate::game::spawning::SpawnView, _: [i32; 3]) -> f32 {
    0.0
}

pub fn carried(data: &SynchedData) -> Option<BlockState> {
    carried_in(data.get(CARRY_STATE))
}

pub fn carried_in(value: &EntityValue) -> Option<BlockState> {
    match value {
        EntityValue::Id(_, id) if *id != 0 => BlockState::from_id(*id as u16),
        _ => None,
    }
}

pub fn set_carried(data: &mut SynchedData, state: Option<BlockState>) {
    data.set(CARRY_STATE, carried_value(state));
}

pub fn carries_block(entity: &Entity) -> bool {
    is_enderman(entity) && carried(&entity.data).is_some()
}

pub fn drop_carried(entity: &Entity, effects: &mut Vec<Effect>) {
    if let Some(state) = carries_block(entity)
        .then(|| carried(&entity.data))
        .flatten()
    {
        effects.push(Effect::DropCarried(state));
    }
}

pub fn aim_entity(entity: &mut Entity, aimed: bool) {
    let Entity {
        data,
        behavior,
        tick_count,
        ..
    } = entity;
    let Behavior::Mob(mob) = behavior else {
        return;
    };
    let MobState { living, kind, .. } = &mut **mob;
    let MobKind::Hostile(Hostile::Enderman(enderman)) = kind else {
        return;
    };
    for (slot, value) in aim(
        &mut enderman.mind,
        &mut living.attributes,
        *tick_count,
        aimed,
    ) {
        data.set(slot, value);
    }
}

pub fn is_enderman(entity: &Entity) -> bool {
    matches!(&entity.behavior, Behavior::Mob(mob) if matches!(mob.kind, MobKind::Hostile(Hostile::Enderman(_))))
}

pub fn carried_value(state: Option<BlockState>) -> EntityValue {
    let wire = i32::from(data_serializers::OPTIONAL_BLOCK_STATE);
    state.map_or(EntityValue::Empty(wire), |state| {
        EntityValue::Id(wire, i32::from(state.id()))
    })
}

pub fn aim(
    mind: &mut EndermanMind,
    attributes: &mut Attributes,
    tick_count: i32,
    aimed: bool,
) -> Vec<(u8, EntityValue)> {
    if !aimed {
        mind.target_change_time = 0;
        attributes.remove_modifier(MOVEMENT_SPEED, ATTACKING);
        return vec![
            (CREEPY, EntityValue::Bool(false)),
            (STARED_AT, EntityValue::Bool(false)),
        ];
    }
    mind.target_change_time = tick_count;
    if attributes.modifier(MOVEMENT_SPEED, ATTACKING).is_none() {
        attributes.add_or_update_transient_modifier(
            MOVEMENT_SPEED,
            ATTACKING,
            f64::from(ATTACKING_BONUS),
            ADD_VALUE,
        );
    }
    vec![(CREEPY, EntityValue::Bool(true))]
}

pub fn register_goals(mob: &mut MobState) {
    mob.navigation.malus.set(PathType::Water, WATER_MALUS);
    let goals = &mut mob.selectors.goals;
    goals.add_goal(0, Box::new(FloatGoal::new()));
    goals.add_goal(1, Box::new(EndermanFreezeWhenLookedAt::default()));
    goals.add_goal(2, Box::new(MeleeAttackGoal::new(ATTACK_SPEED, false)));
    goals.add_goal(
        7,
        Box::new(RandomStrollGoal::water_avoiding_with(
            STROLL_SPEED,
            STROLL_CHANCE,
        )),
    );
    goals.add_goal(8, Box::new(LookAtPlayerGoal::new(LOOK_DISTANCE)));
    goals.add_goal(8, Box::new(RandomLookAroundGoal::default()));
    goals.add_goal(10, Box::new(EndermanLeaveBlockGoal));
    goals.add_goal(11, Box::new(EndermanTakeBlockGoal));
    mob.navigation.path.set_can_float(true);
    let targets = &mut mob.selectors.targets;
    targets.add_goal(1, Box::new(EndermanLookForPlayerGoal::default()));
    targets.add_goal(2, Box::new(HurtByTargetGoal::new()));
    targets.add_goal(
        3,
        Box::new(NearestAttackableTargetGoal::new(Prey::Kinds(PREY), true)),
    );
    targets.add_goal(4, Box::new(ResetUniversalAngerTargetGoal::new(false)));
}
