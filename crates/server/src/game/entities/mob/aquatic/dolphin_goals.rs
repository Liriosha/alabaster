use calcite_ai::{
    AvoidEntityGoal, BreathAirGoal, DolphinJumpGoal, DolphinMoveToItemGoal,
    DolphinPlayWithItemsGoal, DolphinSwimToTreasureGoal, DolphinSwimWithPlayerGoal,
    FollowPlayerRiddenEntityGoal, HurtByTargetGoal, LookAtPlayerGoal, LookStyle, MeleeAttackGoal,
    MoveStyle, RandomLookAroundGoal, RandomSwimmingGoal, Ridden, SmoothSwimming, Threats,
    TryFindLiquidGoal,
};
use calcite_pathfinding::{NavigationKind, PathType};

use super::super::MobState;
use super::super::navigation::Navigation;

const STEERING: SmoothSwimming = SmoothSwimming {
    max_turn_x: 85,
    max_turn_y: 10,
    in_water_speed_modifier: 0.02,
    outside_water_speed_modifier: 0.1,
    apply_gravity: true,
};
const LOOK_FROM_CENTER: i32 = 10;
const SWIM_WITH_PLAYER_SPEED: f64 = 4.0;
const SWIM_SPEED: f64 = 1.0;
const SWIM_INTERVAL: i32 = 10;
const LOOK_DISTANCE: f32 = 6.0;
const JUMP_INTERVAL: i32 = 10;
const MELEE_SPEED: f64 = 1.2f32 as f64;
const AVOID_DISTANCE: f32 = 8.0;
const IGNORED_DAMAGE: &[&str] = &["Guardian"];

pub fn register_goals(mob: &mut MobState) {
    mob.navigation = Navigation::of(
        NavigationKind::WaterBound {
            allow_breaching: true,
        },
        &mob.living,
    );
    mob.navigation.malus.set(PathType::Water, 0.0);
    mob.controls.movement.style = MoveStyle::SmoothSwimming(STEERING);
    mob.controls.look.style = LookStyle::SmoothSwimming {
        max_y_rot_from_center: LOOK_FROM_CENTER,
    };
    mob.can_pick_up_loot = true;
    let goals = &mut mob.selectors.goals;
    goals.add_goal(0, Box::new(BreathAirGoal));
    goals.add_goal(0, Box::new(TryFindLiquidGoal));
    goals.add_goal(1, Box::new(DolphinSwimToTreasureGoal::default()));
    goals.add_goal(
        2,
        Box::new(DolphinSwimWithPlayerGoal::new(SWIM_WITH_PLAYER_SPEED)),
    );
    goals.add_goal(
        4,
        Box::new(RandomSwimmingGoal::new(SWIM_SPEED, SWIM_INTERVAL)),
    );
    goals.add_goal(4, Box::new(RandomLookAroundGoal::default()));
    goals.add_goal(5, Box::new(LookAtPlayerGoal::new(LOOK_DISTANCE)));
    goals.add_goal(5, Box::new(DolphinJumpGoal::new(JUMP_INTERVAL)));
    goals.add_goal(6, Box::new(MeleeAttackGoal::new(MELEE_SPEED, true)));
    goals.add_goal(7, Box::new(DolphinMoveToItemGoal::default()));
    goals.add_goal(8, Box::new(DolphinPlayWithItemsGoal));
    goals.add_goal(
        8,
        Box::new(FollowPlayerRiddenEntityGoal::new(Ridden::Boats)),
    );
    goals.add_goal(
        8,
        Box::new(FollowPlayerRiddenEntityGoal::new(Ridden::Nautiluses)),
    );
    goals.add_goal(
        9,
        Box::new(AvoidEntityGoal::new(
            Threats::Guardians,
            AVOID_DISTANCE,
            1.0,
            1.0,
        )),
    );
    let hurt_by = HurtByTargetGoal::alerting_others(&[]).ignoring_damage_from(IGNORED_DAMAGE);
    mob.selectors.targets.add_goal(1, Box::new(hurt_by));
}
