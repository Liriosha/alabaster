use calcite_random::{LegacyRandom, RandomSource};

use crate::flags::Flags;
use crate::mob::MobView;
use crate::selector::{Goal, adjusted_tick_delay, reduced_tick_delay};

const INTERVAL_TICKS: i32 = 200;
const INTERVAL_SPREAD: i32 = 20;
const SEARCH: [f64; 3] = [8.0; 3];
const LEADER_RANGE_SQR: f64 = 121.0;
const RECALCULATE_TICKS: i32 = 10;
const LEADER_SPEED: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schoolmate {
    pub id: i32,
    pub follower: bool,
    pub can_be_followed: bool,
}

pub trait SchoolView: MobView {
    fn leader(&self) -> Option<i32>;

    fn has_followers(&self) -> bool;

    fn school_size(&self, fish: i32) -> i32;

    fn max_school_size(&self) -> i32;

    fn schoolmates(&self, inflate: [f64; 3]) -> Vec<Schoolmate>;

    fn start_following(&mut self, follower: i32, leader: i32);

    fn stop_following(&mut self);
}

pub fn is_follower<C: SchoolView>(mob: &C) -> bool {
    mob.leader()
        .and_then(|leader| mob.glimpse(leader))
        .is_some_and(|leader| leader.alive)
}

fn in_range_of_leader<C: SchoolView>(mob: &C) -> bool {
    let Some(leader) = mob.leader().and_then(|leader| mob.glimpse(leader)) else {
        return false;
    };
    mob.distance_to_sqr(leader.position) <= LEADER_RANGE_SQR
}

fn next_start_tick(random: &mut LegacyRandom) -> i32 {
    reduced_tick_delay(INTERVAL_TICKS + random.next_int_bounded(INTERVAL_TICKS) % INTERVAL_SPREAD)
}

pub struct FollowFlockLeaderGoal {
    time_to_recalc_path: i32,
    next_start_tick: i32,
}

impl FollowFlockLeaderGoal {
    pub fn new(random: &mut LegacyRandom) -> FollowFlockLeaderGoal {
        FollowFlockLeaderGoal {
            time_to_recalc_path: 0,
            next_start_tick: next_start_tick(random),
        }
    }

    fn gather<C: SchoolView>(mob: &mut C) {
        let candidates: Vec<Schoolmate> = mob
            .schoolmates(SEARCH)
            .into_iter()
            .filter(|fish| fish.can_be_followed || !fish.follower)
            .collect();
        let leader = candidates
            .iter()
            .find(|fish| fish.can_be_followed)
            .map_or(mob.id(), |fish| fish.id);
        let room = usize::try_from(mob.max_school_size() - mob.school_size(leader)).unwrap_or(0);
        let followers: Vec<i32> = candidates
            .iter()
            .filter(|fish| !fish.follower)
            .take(room)
            .filter(|fish| fish.id != leader)
            .map(|fish| fish.id)
            .collect();
        for follower in followers {
            mob.start_following(follower, leader);
        }
    }
}

impl<C: SchoolView> Goal<C> for FollowFlockLeaderGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if mob.has_followers() {
            return false;
        }
        if is_follower(mob) {
            return true;
        }
        if self.next_start_tick > 0 {
            self.next_start_tick -= 1;
            return false;
        }
        self.next_start_tick = next_start_tick(mob.random());
        FollowFlockLeaderGoal::gather(mob);
        is_follower(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        is_follower(mob) && in_range_of_leader(mob)
    }

    fn start(&mut self, _mob: &mut C) {
        self.time_to_recalc_path = 0;
    }

    fn stop(&mut self, mob: &mut C) {
        mob.stop_following();
    }

    fn tick(&mut self, mob: &mut C) {
        self.time_to_recalc_path -= 1;
        if self.time_to_recalc_path > 0 {
            return;
        }
        self.time_to_recalc_path = adjusted_tick_delay(false, RECALCULATE_TICKS);
        if is_follower(mob)
            && let Some(leader) = mob.leader()
        {
            mob.move_to_entity(leader, LEADER_SPEED);
        }
    }
}
