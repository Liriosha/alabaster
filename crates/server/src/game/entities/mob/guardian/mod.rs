mod life;
mod view;

use calcite_ai::{
    GuardianAttackGoal, GuardianRestrictionGoal, GuardianStrollGoal, LookAtGuardianGoal,
    LookAtPlayerGoal, MoveStyle, NearestAttackableTargetGoal, Prey, RandomLookAroundGoal,
};
use calcite_data::entity_data_ids::{GUARDIAN_DATA_ID_ATTACK_TARGET, GUARDIAN_DATA_ID_MOVING};
use calcite_pathfinding::{NavigationKind, PathType};

use super::MobState;
use super::navigation::Navigation;
use super::voice::{Voice, sound_id};
use crate::game::entities::data::SynchedData;
use crate::game::spawning::SpawnView;
pub use life::{THORNS_DAMAGE, ai_step_start, hurt_by, travel};
pub use view::custom_server_ai_step;

pub const GUARDIAN: &str = "minecraft:guardian";
pub const ELDER_GUARDIAN: &str = "minecraft:elder_guardian";
pub const EXPERIENCE: i32 = 10;
pub const AMBIENT_INTERVAL: i32 = 160;
pub const MAX_HEAD_X_ROT: i32 = 180;
const ATTACK_TICKS: i32 = 80;
const ELDER_ATTACK_TICKS: i32 = 60;
const STROLL_INTERVAL: i32 = 80;
const ELDER_STROLL_INTERVAL: i32 = 400;
const SPEED: f64 = 1.0;
const PLAYER_LOOK_DISTANCE: f32 = 8.0;
const KIN_LOOK_DISTANCE: f32 = 12.0;
const KIN_LOOK_PROBABILITY: f32 = 0.01;
const TARGET_INTERVAL: i32 = 10;
const NEAREST_TARGET_SQR: f64 = 9.0;
const PREY: &[&str] = &[
    "minecraft:player",
    "minecraft:squid",
    "minecraft:glow_squid",
    "minecraft:axolotl",
];
const WATER_WALK_VALUE: f32 = 10.0;

pub struct Guardian {
    pub elder: bool,
    pub stroll_triggered: bool,
}

struct Voices {
    ambient: [&'static str; 2],
    hurt: [&'static str; 2],
    death: [&'static str; 2],
}

const GUARDIAN_VOICES: Voices = Voices {
    ambient: [
        "minecraft:entity.guardian.ambient",
        "minecraft:entity.guardian.ambient_land",
    ],
    hurt: [
        "minecraft:entity.guardian.hurt",
        "minecraft:entity.guardian.hurt_land",
    ],
    death: [
        "minecraft:entity.guardian.death",
        "minecraft:entity.guardian.death_land",
    ],
};

const ELDER_VOICES: Voices = Voices {
    ambient: [
        "minecraft:entity.elder_guardian.ambient",
        "minecraft:entity.elder_guardian.ambient_land",
    ],
    hurt: [
        "minecraft:entity.elder_guardian.hurt",
        "minecraft:entity.elder_guardian.hurt_land",
    ],
    death: [
        "minecraft:entity.elder_guardian.death",
        "minecraft:entity.elder_guardian.death_land",
    ],
};

impl Guardian {
    pub fn create(name: &str) -> Option<Guardian> {
        match name {
            GUARDIAN => Some(Guardian {
                elder: false,
                stroll_triggered: false,
            }),
            ELDER_GUARDIAN => Some(Guardian {
                elder: true,
                stroll_triggered: false,
            }),
            _ => None,
        }
    }

    pub fn class_name(&self) -> &'static str {
        if self.elder {
            "ElderGuardian"
        } else {
            "Guardian"
        }
    }

    pub fn attack_duration(&self) -> i32 {
        if self.elder {
            ELDER_ATTACK_TICKS
        } else {
            ATTACK_TICKS
        }
    }

    fn voices(&self) -> &'static Voices {
        if self.elder {
            &ELDER_VOICES
        } else {
            &GUARDIAN_VOICES
        }
    }

    pub fn voice(&self, voice: Voice, in_water: bool) -> Option<u32> {
        let voices = self.voices();
        let pair = match voice {
            Voice::Ambient => voices.ambient,
            Voice::Hurt => voices.hurt,
            Voice::Death => voices.death,
            Voice::Eat | Voice::Step => return None,
        };
        Some(sound_id(pair[usize::from(!in_water)]))
    }
}

pub fn moving(data: &SynchedData) -> bool {
    data.boolean(GUARDIAN_DATA_ID_MOVING)
}

pub fn active_attack_target(data: &SynchedData) -> i32 {
    data.int(GUARDIAN_DATA_ID_ATTACK_TARGET)
}

pub fn walk_target_value(level: &dyn SpawnView, block: [i32; 3]) -> f32 {
    if level.block(block).fluid().is_water() {
        return WATER_WALK_VALUE + level.pathfinding_cost_from_light(block);
    }
    super::monster::walk_target_value(level, block)
}

pub fn register_goals(mob: &mut MobState) {
    let super::MobKind::Guardian(guardian) = &mob.kind else {
        return;
    };
    let elder = guardian.elder;
    mob.navigation = Navigation::of(
        NavigationKind::WaterBound {
            allow_breaching: false,
        },
        &mob.living,
    );
    mob.navigation.malus.set(PathType::Water, 0.0);
    mob.controls.movement.style = MoveStyle::Guardian { phase: 0 };
    mob.persistence_required |= elder;
    let interval = if elder {
        ELDER_STROLL_INTERVAL
    } else {
        STROLL_INTERVAL
    };
    let goals = &mut mob.selectors.goals;
    goals.add_goal(4, Box::new(GuardianAttackGoal::default()));
    goals.add_goal(5, Box::new(GuardianRestrictionGoal::new(SPEED)));
    goals.add_goal(7, Box::new(GuardianStrollGoal::new(SPEED, interval)));
    goals.add_goal(8, Box::new(LookAtPlayerGoal::new(PLAYER_LOOK_DISTANCE)));
    goals.add_goal(
        8,
        Box::new(LookAtGuardianGoal::new(
            KIN_LOOK_DISTANCE,
            KIN_LOOK_PROBABILITY,
        )),
    );
    goals.add_goal(9, Box::new(RandomLookAroundGoal::default()));
    let nearest = NearestAttackableTargetGoal::with(Prey::Kinds(PREY), TARGET_INTERVAL, true, None)
        .farther_than(NEAREST_TARGET_SQR);
    mob.selectors.targets.add_goal(1, Box::new(nearest));
}
