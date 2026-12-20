use calcite_ai::{
    FloatGoal, HurtByTargetGoal, LookAtMobGoal, LookAtPlayerGoal, MoveStyle,
    NearestAttackableTargetGoal, Prey, VexChargeAttackGoal, VexCopyOwnerTargetGoal,
    VexRandomMoveGoal,
};
use calcite_data::damage_type_ids::STARVE;
use calcite_items::EquipmentSlot;
use calcite_nbt::{Compound, Tag};
use calcite_protocol::play::EntityValue;
use calcite_random::RandomSource;

use super::super::hurt::{Place, hurt};
use super::super::spawn::{Circumstances, finalize_mob};
use super::super::spawn_gear::enchant_spawned_equipment;
use super::super::voice::{Voice, sound_id};
use super::super::{MobKind, MobState, mob_mut};
use super::Hostile;
use crate::game::entities::data::NO_GRAVITY;
use crate::game::entities::default_stack;
use crate::game::entities::entity::{Behavior, Entity};
use crate::game::entities::tick::Effect;
use crate::game::play::DamageSource;

pub const VEX: &str = "minecraft:vex";
pub const EXPERIENCE: i32 = 3;
const STARVE_DAMAGE: f32 = 1.0;
const STARVE_INTERVAL: i32 = 20;
const IRON_SWORD: &str = "minecraft:iron_sword";
const BOUND_POS: &str = "bound_pos";
const LIFE_TICKS: &str = "life_ticks";
const OWNER: &str = "owner";
const RAIDER_CLASS: &str = "Raider";
const PLAYER_LOOK: f32 = 3.0;
const PLAYER_LOOK_CHANCE: f32 = 1.0;
const MOB_LOOK: f32 = 8.0;

#[derive(Default)]
pub struct Vex {
    pub owner: Option<u128>,
    pub bound: Option<[i32; 3]>,
    pub life: Option<i32>,
}

impl Vex {
    pub fn voice(&self, voice: Voice) -> Option<u32> {
        let name = match voice {
            Voice::Ambient => "minecraft:entity.vex.ambient",
            Voice::Hurt => "minecraft:entity.vex.hurt",
            Voice::Death => "minecraft:entity.vex.death",
            Voice::Step | Voice::Eat => return None,
        };
        Some(sound_id(name))
    }

    pub fn save(&self, put: &mut impl FnMut(&str, Tag)) {
        if let Some(bound) = self.bound {
            put(BOUND_POS, Tag::IntArray(bound.to_vec()));
        }
        if let Some(life) = self.life {
            put(LIFE_TICKS, Tag::Int(life));
        }
        if let Some(owner) = self.owner {
            put(OWNER, Tag::from_uuid(owner));
        }
    }

    pub fn load(&mut self, tag: &Compound) {
        self.bound = match tag.int_array(BOUND_POS) {
            Some(&[x, y, z]) => Some([x, y, z]),
            _ => None,
        };
        self.life = tag.int(LIFE_TICKS);
        self.owner = match tag.int_array(OWNER) {
            Some(&[a, b, c, d]) => Some(
                [a, b, c, d]
                    .iter()
                    .fold(0, |uuid, &part| uuid << 32 | u128::from(part as u32)),
            ),
            _ => None,
        };
    }
}

pub fn register_goals(mob: &mut MobState) {
    mob.controls.movement.style = MoveStyle::Vex;
    mob.navigation.path.set_can_float(true);
    let goals = &mut mob.selectors.goals;
    goals.add_goal(0, Box::new(FloatGoal::new()));
    goals.add_goal(4, Box::new(VexChargeAttackGoal));
    goals.add_goal(8, Box::new(VexRandomMoveGoal));
    goals.add_goal(
        9,
        Box::new(LookAtPlayerGoal::with(
            PLAYER_LOOK,
            PLAYER_LOOK_CHANCE,
            false,
        )),
    );
    goals.add_goal(10, Box::new(LookAtMobGoal::new(MOB_LOOK)));
    let targets = &mut mob.selectors.targets;
    targets.add_goal(
        1,
        Box::new(HurtByTargetGoal::alerting_others(&[]).ignoring_damage_from(&[RAIDER_CLASS])),
    );
    targets.add_goal(2, Box::new(VexCopyOwnerTargetGoal::default()));
    targets.add_goal(
        3,
        Box::new(NearestAttackableTargetGoal::new(Prey::Players, true)),
    );
}

pub fn is_vex(entity: &Entity) -> bool {
    matches!(&entity.behavior, Behavior::Mob(mob) if matches!(mob.kind, MobKind::Hostile(Hostile::Vex(_))))
}

fn vex_mut(entity: &mut Entity) -> Option<&mut Vex> {
    match &mut entity.behavior {
        Behavior::Mob(mob) => match &mut mob.kind {
            MobKind::Hostile(Hostile::Vex(vex)) => Some(vex),
            _ => None,
        },
        _ => None,
    }
}

pub fn bind(entity: &mut Entity, owner: u128, bound: [i32; 3], life: i32) {
    if let Some(vex) = vex_mut(entity) {
        *vex = Vex {
            owner: Some(owner),
            bound: Some(bound),
            life: Some(life),
        };
    }
}

pub fn owner(entity: &Entity) -> Option<u128> {
    match &entity.behavior {
        Behavior::Mob(mob) => match &mob.kind {
            MobKind::Hostile(Hostile::Vex(vex)) => vex.owner,
            _ => None,
        },
        _ => None,
    }
}

pub fn tick_start(entity: &mut Entity) {
    if is_vex(entity) {
        entity.no_physics = true;
    }
}

pub fn tick_end(entity: &mut Entity, place: &Place, effects: &mut Vec<Effect>) {
    if !is_vex(entity) {
        return;
    }
    entity.no_physics = false;
    entity.data.set(NO_GRAVITY, EntityValue::Bool(true));
    let starving = vex_mut(entity)
        .and_then(|vex| vex.life.as_mut())
        .is_some_and(|life| {
            *life -= 1;
            if *life > 0 {
                return false;
            }
            *life = STARVE_INTERVAL;
            true
        });
    if starving {
        hurt(
            entity,
            &DamageSource::of(STARVE.get()),
            STARVE_DAMAGE,
            place,
            effects,
        );
    }
}

pub fn finalize(entity: &mut Entity, spawn: &Circumstances, random: &mut impl RandomSource) {
    let mob = mob_mut(&mut entity.behavior);
    mob.equipment
        .set(EquipmentSlot::MainHand, default_stack(IRON_SWORD));
    mob.equipment.set_drop_chance(EquipmentSlot::MainHand, 0.0);
    enchant_spawned_equipment(mob, random, &spawn.hazard);
    finalize_mob(entity, random);
}
