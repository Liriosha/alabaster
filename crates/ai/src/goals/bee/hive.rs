use super::{
    BeeView, base_can_use, beehive, closer_than, hive_valid, pathfind_randomly_towards, too_far,
    wants_to_enter_hive,
};
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::mob::MobView;
use crate::selector::{Goal, adjusted_tick_delay};

const ENTER_DISTANCE: f64 = 2.0;
const MAX_TRAVELLING_TICKS: i32 = 2400;
const MAX_BLACKLISTED: usize = 3;
const TICKS_BEFORE_HIVE_DROP: i32 = 60;
const PATHFIND_WHEN_CLOSER_THAN: i32 = 16;
const REACHED_DISTANCE: i32 = 2;
const CLOSE_ENOUGH_DISTANCE: i32 = 3;
const DIRECT_PATH_NODES: f32 = 10.0;
const DIRECT_SPEED: f64 = 1.0;
const HIVE_SEARCH_DISTANCE: i32 = 20;
const LOCATE_COOLDOWN: i32 = 200;

fn closer_to_center_than<C: MobView>(mob: &C, [x, y, z]: [i32; 3], distance: f64) -> bool {
    let [px, py, pz] = mob.body().position();
    let [dx, dy, dz] = [
        f64::from(x) + 0.5 - px,
        f64::from(y) + 0.5 - py,
        f64::from(z) + 0.5 - pz,
    ];
    dx * dx + dy * dy + dz * dz < distance * distance
}

pub struct BeeEnterHiveGoal;

impl<C: BeeView> Goal<C> for BeeEnterHiveGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        base_can_use(mob, |mob| {
            let Some(hive) = mob.bee().hive_pos else {
                return false;
            };
            if !wants_to_enter_hive(mob) || !closer_to_center_than(mob, hive, ENTER_DISTANCE) {
                return false;
            }
            match beehive(mob) {
                Some(room) if !room.full => true,
                Some(_) => {
                    mob.bee_mut().hive_pos = None;
                    false
                }
                None => false,
            }
        })
    }

    fn can_continue_to_use(&mut self, _mob: &mut C) -> bool {
        false
    }

    fn start(&mut self, mob: &mut C) {
        if beehive(mob).is_some()
            && let Some(hive) = mob.bee().hive_pos
        {
            mob.enter_hive(hive);
        }
    }
}

#[derive(Default)]
pub struct BeeGoToHiveGoal {
    last_path: Option<Vec<[i32; 3]>>,
    ticks_stuck: i32,
}

impl BeeGoToHiveGoal {
    fn usable<C: BeeView>(&self, mob: &mut C) -> bool {
        let Some(hive) = mob.bee().hive_pos else {
            return false;
        };
        !too_far(mob, hive)
            && mob.home().is_none()
            && wants_to_enter_hive(mob)
            && !reached_target(mob, hive)
            && mob.is_beehive(hive)
    }

    fn drop_and_blacklist_hive<C: BeeView>(mob: &mut C) {
        let bee = mob.bee_mut();
        if let Some(hive) = bee.hive_pos {
            bee.blacklisted_hives.push(hive);
            while bee.blacklisted_hives.len() > MAX_BLACKLISTED {
                bee.blacklisted_hives.remove(0);
            }
        }
        bee.drop_hive();
    }

    fn pathfind_directly_towards<C: BeeView>(mob: &mut C, hive: [i32; 3]) -> bool {
        let close_enough = if closer_than(mob, hive, CLOSE_ENOUGH_DISTANCE) {
            1
        } else {
            2
        };
        mob.set_max_visited_nodes_multiplier(DIRECT_PATH_NODES);
        mob.move_to_block(hive, close_enough, DIRECT_SPEED);
        mob.path_glance().is_some_and(|path| path.can_reach)
    }

    fn approach<C: BeeView>(&mut self, mob: &mut C, hive: [i32; 3]) {
        if !Self::pathfind_directly_towards(mob, hive) {
            return Self::drop_and_blacklist_hive(mob);
        }
        let nodes = mob.path_glance().map(|path| path.nodes);
        if self.last_path.is_some() && nodes == self.last_path {
            self.ticks_stuck += 1;
            if self.ticks_stuck > TICKS_BEFORE_HIVE_DROP {
                mob.bee_mut().drop_hive();
                self.ticks_stuck = 0;
            }
        } else {
            self.last_path = nodes;
        }
    }
}

fn reached_target<C: BeeView>(mob: &C, hive: [i32; 3]) -> bool {
    closer_than(mob, hive, REACHED_DISTANCE)
        || mob
            .path_glance()
            .is_some_and(|path| path.target == hive && path.can_reach && path.done)
}

impl<C: BeeView> Goal<C> for BeeGoToHiveGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        base_can_use(mob, |mob| self.usable(mob))
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        base_can_use(mob, |mob| self.usable(mob))
    }

    fn start(&mut self, mob: &mut C) {
        mob.bee_mut().hive_travelling_ticks = 0;
        self.ticks_stuck = 0;
    }

    fn stop(&mut self, mob: &mut C) {
        mob.bee_mut().hive_travelling_ticks = 0;
        self.ticks_stuck = 0;
        mob.stop_navigation();
        mob.reset_max_visited_nodes_multiplier();
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(hive) = mob.bee().hive_pos else {
            return;
        };
        mob.bee_mut().hive_travelling_ticks += 1;
        if mob.bee().hive_travelling_ticks > adjusted_tick_delay(false, MAX_TRAVELLING_TICKS) {
            return Self::drop_and_blacklist_hive(mob);
        }
        if mob.navigation_in_progress() {
            return;
        }
        if closer_than(mob, hive, PATHFIND_WHEN_CLOSER_THAN) {
            self.approach(mob, hive);
        } else if too_far(mob, hive) {
            mob.bee_mut().drop_hive();
        } else {
            pathfind_randomly_towards(mob, hive);
        }
    }
}

pub struct BeeLocateHiveGoal;

impl<C: BeeView> Goal<C> for BeeLocateHiveGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        base_can_use(mob, |mob| {
            mob.bee().hive_cooldown == 0 && mob.bee().hive_pos.is_none() && wants_to_enter_hive(mob)
        })
    }

    fn can_continue_to_use(&mut self, _mob: &mut C) -> bool {
        false
    }

    fn start(&mut self, mob: &mut C) {
        mob.bee_mut().hive_cooldown = LOCATE_COOLDOWN;
        let here = mob.body().block_position();
        let distance = |pos: &[i32; 3]| {
            (0..3)
                .map(|axis| f64::from(pos[axis] - here[axis]).powi(2))
                .sum::<f64>()
        };
        let mut hives: Vec<[i32; 3]> = mob
            .bee_homes(HIVE_SEARCH_DISTANCE)
            .into_iter()
            .filter(|pos| mob.hive_at(*pos).is_some_and(|hive| !hive.full))
            .collect();
        hives.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
        let Some(&nearest) = hives.first() else {
            return;
        };
        let bee = mob.bee_mut();
        if let Some(free) = hives
            .iter()
            .find(|pos| !bee.blacklisted_hives.contains(pos))
        {
            bee.hive_pos = Some(*free);
            return;
        }
        bee.blacklisted_hives.clear();
        bee.hive_pos = Some(nearest);
    }
}

pub struct ValidateHiveGoal {
    last_validate_tick: i64,
}

impl Default for ValidateHiveGoal {
    fn default() -> ValidateHiveGoal {
        ValidateHiveGoal {
            last_validate_tick: -1,
        }
    }
}

impl<C: BeeView> Goal<C> for ValidateHiveGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        base_can_use(mob, |mob| {
            mob.game_time() > self.last_validate_tick + i64::from(mob.bee().validate_hive_cooldown)
        })
    }

    fn can_continue_to_use(&mut self, _mob: &mut C) -> bool {
        false
    }

    fn start(&mut self, mob: &mut C) {
        if let Some(hive) = mob.bee().hive_pos
            && mob.loaded(hive)
            && !hive_valid(mob)
        {
            mob.bee_mut().drop_hive();
        }
        self.last_validate_tick = mob.game_time();
    }
}
