use calcite_ai::{CubeSearchForItemsGoal, MoveStyle, TemptGoal};

use super::super::MobState;
use super::super::ageable::in_item_tag;
use super::sulfur::{FOOD, SWALLOWABLE};

const TEMPT_PRIORITY: i32 = 2;
const SEARCH_PRIORITY: i32 = 3;
const TEMPT_SPEED: f64 = 1.0;
const TEMPT_STOP_DISTANCE: f64 = 1.0;

pub fn add_behaviour_goals(mob: &mut MobState) {
    let goals = &mut mob.selectors.goals;
    let swallowable = Box::new(|item: u32| in_item_tag(item, SWALLOWABLE));
    let food = Box::new(|item: u32| in_item_tag(item, FOOD));
    goals.add_goal(
        TEMPT_PRIORITY,
        Box::new(TemptGoal::for_cube(
            TEMPT_SPEED,
            swallowable,
            food,
            TEMPT_STOP_DISTANCE,
        )),
    );
    goals.add_goal(SEARCH_PRIORITY, Box::new(CubeSearchForItemsGoal::default()));
}

pub fn follow_swallowing(mob: &mut MobState, swallowed: bool) {
    if !swallowed {
        super::cube::register_goals(mob);
        return;
    }
    let halts = mob
        .selectors
        .goals
        .running()
        .any(|goal| goal.halts_hopping_on_stop());
    mob.selectors.goals.clear();
    if halts && matches!(mob.controls.movement.style, MoveStyle::Cube(_)) {
        mob.controls.movement.set_wanted_movement(0.0);
    }
    mob.living.speed = 0.0;
}
