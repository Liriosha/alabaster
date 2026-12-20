use calcite_ai::{
    ClimbOnTopOfPowderSnowGoal, FloatGoal, HurtByTargetGoal, LookAtPlayerGoal, MeleeAttackGoal,
    NearestAttackableTargetGoal, Prey, RandomLookAroundGoal, RandomStrollGoal,
};
use calcite_nbt::{Compound, Tag};

use super::super::MobState;
use super::super::voice::{Voice, sound_id};

pub const ENDERMITE: &str = "minecraft:endermite";
pub const EXPERIENCE: i32 = 3;
const MAX_LIFE: i32 = 2400;
const LIFETIME: &str = "Lifetime";
const ATTACK_SPEED: f64 = 1.0;
const STROLL_SPEED: f64 = 1.0;
const LOOK_DISTANCE: f32 = 8.0;

#[derive(Default)]
pub struct Endermite {
    pub life: i32,
}

impl Endermite {
    pub fn voice(&self, voice: Voice) -> Option<u32> {
        let name = match voice {
            Voice::Ambient => "minecraft:entity.endermite.ambient",
            Voice::Hurt => "minecraft:entity.endermite.hurt",
            Voice::Death => "minecraft:entity.endermite.death",
            Voice::Step => "minecraft:entity.endermite.step",
            Voice::Eat => return None,
        };
        Some(sound_id(name))
    }

    pub fn save(&self, put: &mut impl FnMut(&str, Tag)) {
        put(LIFETIME, Tag::Int(self.life));
    }

    pub fn load(&mut self, tag: &Compound) {
        self.life = tag.int(LIFETIME).unwrap_or(0);
    }

    pub fn age(&mut self, persistent: bool) -> bool {
        if !persistent {
            self.life += 1;
        }
        self.life >= MAX_LIFE
    }
}

pub fn register_goals(mob: &mut MobState) {
    let goals = &mut mob.selectors.goals;
    goals.add_goal(1, Box::new(FloatGoal::new()));
    goals.add_goal(1, Box::new(ClimbOnTopOfPowderSnowGoal));
    goals.add_goal(2, Box::new(MeleeAttackGoal::new(ATTACK_SPEED, false)));
    goals.add_goal(3, Box::new(RandomStrollGoal::water_avoiding(STROLL_SPEED)));
    goals.add_goal(7, Box::new(LookAtPlayerGoal::new(LOOK_DISTANCE)));
    goals.add_goal(8, Box::new(RandomLookAroundGoal::default()));
    mob.navigation.path.set_can_float(true);
    let targets = &mut mob.selectors.targets;
    targets.add_goal(1, Box::new(HurtByTargetGoal::alerting_others(&[])));
    targets.add_goal(
        2,
        Box::new(NearestAttackableTargetGoal::new(Prey::Players, true)),
    );
}
