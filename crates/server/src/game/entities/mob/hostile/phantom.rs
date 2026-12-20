use calcite_ai::{
    LookStyle, MoveStyle, PHANTOM_START_SPEED, PhantomAttackPlayerTargetGoal,
    PhantomAttackStrategyGoal, PhantomCircleAroundAnchorGoal, PhantomPhase, PhantomSweepAttackGoal,
};
use calcite_data::attribute_ids::ATTACK_DAMAGE;
use calcite_data::entity_data_ids::PHANTOM_ID_SIZE;
use calcite_nbt::{Compound, Tag};
use calcite_protocol::play::EntityValue;

use super::super::voice::{Voice, sound_id};
use super::super::{MobKind, MobState, state};
use super::Hostile;
use crate::game::entities::data::SynchedData;
use crate::game::entities::entity::Entity;
use crate::game::play::attributes::Attributes;
use crate::game::play::body::{Physique, Place};
use crate::physics::Dimensions;

pub const PHANTOM: &str = "minecraft:phantom";
pub const EXPERIENCE: i32 = 5;
const ANCHOR_POS: &str = "anchor_pos";
const SIZE: &str = "size";
const MAX_SIZE: i32 = 64;
const BASE_DAMAGE: i32 = 6;
const SIZE_SCALE: f32 = 0.15;
const ANCHOR_ABOVE_SPAWN: i32 = 5;
const FLYING_SPEED: f32 = 0.2;
const FLAP_PERIOD: i32 = 25;
const FLAP_OFFSET: i32 = 3;

#[derive(Default)]
pub struct Phantom {
    pub anchor: Option<[i32; 3]>,
    pub phase: PhantomPhase,
    pub move_target: [f64; 3],
}

impl Phantom {
    pub fn voice(&self, voice: Voice) -> Option<u32> {
        let name = match voice {
            Voice::Ambient => "minecraft:entity.phantom.ambient",
            Voice::Hurt => "minecraft:entity.phantom.hurt",
            Voice::Death => "minecraft:entity.phantom.death",
            Voice::Step | Voice::Eat => return None,
        };
        Some(sound_id(name))
    }

    pub fn save(&self, data: &SynchedData, put: &mut impl FnMut(&str, Tag)) {
        if let Some(anchor) = self.anchor {
            put(ANCHOR_POS, Tag::IntArray(anchor.to_vec()));
        }
        put(SIZE, Tag::Int(data.int(PHANTOM_ID_SIZE)));
    }

    pub fn load(&mut self, tag: &Compound, data: &mut SynchedData, attributes: &mut Attributes) {
        self.anchor = match tag.int_array(ANCHOR_POS) {
            Some(&[x, y, z]) => Some([x, y, z]),
            _ => None,
        };
        let size = tag.int(SIZE).unwrap_or(0).clamp(0, MAX_SIZE);
        if data.int(PHANTOM_ID_SIZE) != size {
            data.set(PHANTOM_ID_SIZE, EntityValue::Int(size));
            attributes.set_base(ATTACK_DAMAGE, f64::from(BASE_DAMAGE + size));
        }
    }
}

pub fn walk_target_value(_: &dyn crate::game::spawning::SpawnView, _: [i32; 3]) -> f32 {
    0.0
}

pub fn scale(data: &SynchedData) -> f32 {
    1.0 + SIZE_SCALE * data.int(PHANTOM_ID_SIZE) as f32
}

pub fn dimensions(adult: Dimensions, data: &SynchedData) -> Dimensions {
    adult.scaled(scale(data))
}

pub fn register_goals(mob: &mut MobState) {
    mob.controls.movement.style = MoveStyle::Phantom {
        speed: PHANTOM_START_SPEED,
    };
    mob.controls.look.style = LookStyle::Still;
    mob.controls.body.rigid = true;
    let goals = &mut mob.selectors.goals;
    goals.add_goal(1, Box::new(PhantomAttackStrategyGoal::default()));
    goals.add_goal(2, Box::new(PhantomSweepAttackGoal::default()));
    goals.add_goal(3, Box::new(PhantomCircleAroundAnchorGoal::default()));
    mob.selectors
        .targets
        .add_goal(1, Box::new(PhantomAttackPlayerTargetGoal::default()));
}

pub fn is_phantom(entity: &Entity) -> bool {
    matches!(
        state(entity).map(|mob| &mob.kind),
        Some(MobKind::Hostile(Hostile::Phantom(_)))
    )
}

pub fn flapping(entity: &Entity) -> bool {
    (entity.id * FLAP_OFFSET + entity.tick_count) % FLAP_PERIOD == 0
}

pub fn finalize(kind: &mut MobKind, [x, y, z]: [i32; 3]) {
    if let MobKind::Hostile(Hostile::Phantom(phantom)) = kind {
        phantom.anchor = Some([x, y + ANCHOR_ABOVE_SPAWN, z]);
    }
}

pub fn travel(entity: &mut Entity, place: &Place, physique: &Physique, input: [f32; 3]) -> bool {
    if !is_phantom(entity) {
        return false;
    }
    super::super::flight::travel_flying(entity, place, physique, input, FLYING_SPEED);
    true
}
