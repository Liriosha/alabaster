use calcite_ai::{
    ClimbOnTopOfPowderSnowGoal, FloatGoal, HurtByTargetGoal, MeleeAttackGoal,
    NearestAttackableTargetGoal, Prey, SilverfishMergeWithStoneGoal, SilverfishView,
    SilverfishWakeUpFriendsGoal,
};
use calcite_data::damage_tags::ALWAYS_TRIGGERS_SILVERFISH;
use calcite_data::game_rule_ids::MOB_GRIEFING;
use calcite_data::{host_block, infested_block};
use calcite_protocol::play;

use super::super::MobState;
use super::super::view::MobCtx;
use super::super::voice::{Voice, sound_id};
use super::Hostile;
use crate::game::entities::tick::Effect;
use crate::game::play::DamageSource;
use crate::game::spawning::SpawnView;

pub const SILVERFISH: &str = "minecraft:silverfish";
const ATTACK_SPEED: f64 = 1.0;
const HOST_WALK_TARGET: f32 = 10.0;
const SPAWN_ANIM_EVENT: u8 = 20;

#[derive(Default)]
pub struct Silverfish {
    pub look_for_friends: i32,
}

impl Silverfish {
    pub fn voice(&self, voice: Voice) -> Option<u32> {
        let name = match voice {
            Voice::Ambient => "minecraft:entity.silverfish.ambient",
            Voice::Hurt => "minecraft:entity.silverfish.hurt",
            Voice::Death => "minecraft:entity.silverfish.death",
            Voice::Step => "minecraft:entity.silverfish.step",
            Voice::Eat => return None,
        };
        Some(sound_id(name))
    }

    pub fn hurt_by(&mut self, source: &DamageSource) {
        if source.causing.is_some() || source.is(ALWAYS_TRIGGERS_SILVERFISH) {
            self.look_for_friends = calcite_ai::notify_hurt(self.look_for_friends);
        }
    }
}

pub fn register_goals(mob: &mut MobState) {
    let goals = &mut mob.selectors.goals;
    goals.add_goal(1, Box::new(FloatGoal::new()));
    goals.add_goal(1, Box::new(ClimbOnTopOfPowderSnowGoal));
    goals.add_goal(3, Box::new(SilverfishWakeUpFriendsGoal));
    goals.add_goal(4, Box::new(MeleeAttackGoal::new(ATTACK_SPEED, false)));
    goals.add_goal(5, Box::new(SilverfishMergeWithStoneGoal::default()));
    let targets = &mut mob.selectors.targets;
    targets.add_goal(1, Box::new(HurtByTargetGoal::alerting_others(&[])));
    targets.add_goal(
        2,
        Box::new(NearestAttackableTargetGoal::new(Prey::Players, true)),
    );
}

pub fn walk_target_value(level: &dyn SpawnView, [x, y, z]: [i32; 3]) -> f32 {
    if infested_block(level.block([x, y - 1, z]).block()).is_some() {
        return HOST_WALK_TARGET;
    }
    super::super::monster::walk_target_value(level, [x, y, z])
}

impl MobCtx<'_> {
    fn silverfish(&self) -> Option<&Silverfish> {
        match self.hostile.as_deref() {
            Some(Hostile::Silverfish(silverfish)) => Some(silverfish),
            _ => None,
        }
    }
}

impl SilverfishView for MobCtx<'_> {
    fn mob_griefing(&self) -> bool {
        self.me.world.rules.boolean(MOB_GRIEFING)
    }

    fn look_for_friends(&self) -> i32 {
        self.silverfish()
            .map_or(0, |silverfish| silverfish.look_for_friends)
    }

    fn set_look_for_friends(&mut self, ticks: i32) {
        if let Some(Hostile::Silverfish(silverfish)) = self.hostile.as_deref_mut() {
            silverfish.look_for_friends = ticks;
        }
    }

    fn is_infested(&self, block: [i32; 3]) -> bool {
        host_block(self.me.world.block_state(self.me.level, block).block()).is_some()
    }

    fn wake_friend(&mut self, block: [i32; 3], griefing: bool) {
        self.strike(Effect::WakeInfested(block, griefing));
    }

    fn is_host_block(&self, block: [i32; 3]) -> bool {
        infested_block(self.me.world.block_state(self.me.level, block).block()).is_some()
    }

    fn merge_into(&mut self, block: [i32; 3]) {
        self.effects.push(Effect::MergeIntoStone(block));
        self.effects.push(Effect::ToTrackers(play::entity_event(
            self.id,
            SPAWN_ANIM_EVENT,
        )));
        self.effects.push(Effect::Discard);
    }
}
