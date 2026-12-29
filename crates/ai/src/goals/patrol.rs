use calcite_java::mth;
use calcite_random::RandomSource;

use crate::brain::vec::{add, block_of, normalize, scale, subtract};
use crate::combat::CombatView;
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::selector::Goal;

const NAVIGATION_FAILED_COOLDOWN: i64 = 200;
const ARRIVED: f64 = 10.0;
const SWING: f32 = 90.0;
const SWING_SHARE: f64 = 0.4;
const STRIDE: f64 = 10.0;
const WANDER: i32 = 16;
const WANDER_OFFSET: i32 = 8;
const CENTER: f64 = 0.5;

pub trait PatrollerView: CombatView {
    fn patrolling(&self) -> bool;

    fn set_patrolling(&mut self, patrolling: bool);

    fn patrol_leader(&self) -> bool;

    fn patrol_target(&self) -> Option<[i32; 3]>;

    fn set_patrol_target(&mut self, target: [i32; 3]);

    fn patrol_companions(&self) -> Vec<i32>;

    fn set_companion_patrol_target(&mut self, companion: i32, target: [i32; 3]);

    fn motion_blocking_top(&self, block: [i32; 3]) -> [i32; 3];

    fn find_patrol_target(&mut self) {
        let [x, y, z] = self.body().block_position();
        let random = self.random();
        let dx = -500 + random.next_int_bounded(1000);
        let dz = -500 + random.next_int_bounded(1000);
        self.set_patrol_target([x + dx, y, z + dz]);
    }
}

pub struct LongDistancePatrolGoal {
    speed: f64,
    leader_speed: f64,
    cooldown_until: i64,
}

impl LongDistancePatrolGoal {
    pub fn new(speed: f64, leader_speed: f64) -> LongDistancePatrolGoal {
        LongDistancePatrolGoal {
            speed,
            leader_speed,
            cooldown_until: -1,
        }
    }

    fn step_target<C: PatrollerView>(mob: &C, patrol_target: [i32; 3]) -> [i32; 3] {
        let [x, y, z] = patrol_target;
        let target = [f64::from(x) + CENTER, f64::from(y), f64::from(z) + CENTER];
        let position = mob.body().position();
        let [dx, dy, dz] = subtract(position, target);
        let (cos, sin) = (
            f64::from(mth::cos(f64::from(SWING))),
            f64::from(mth::sin(f64::from(SWING))),
        );
        let swung = [dx * cos + dz * sin, dy, dz * cos - dx * sin];
        let target = add(scale(swung, SWING_SHARE), target);
        let stride = add(
            scale(normalize(subtract(target, position)), STRIDE),
            position,
        );
        mob.motion_blocking_top(block_of(stride))
    }

    fn move_randomly<C: PatrollerView>(&self, mob: &mut C) -> bool {
        let [x, y, z] = mob.body().block_position();
        let random = mob.random();
        let dx = -WANDER_OFFSET + random.next_int_bounded(WANDER);
        let dz = -WANDER_OFFSET + random.next_int_bounded(WANDER);
        let [x, y, z] = mob.motion_blocking_top([x + dx, y, z + dz]);
        mob.move_to([f64::from(x), f64::from(y), f64::from(z)], self.speed)
    }
}

fn closer_to_center([x, y, z]: [i32; 3], position: [f64; 3], distance: f64) -> bool {
    let center = [
        f64::from(x) + CENTER,
        f64::from(y) + CENTER,
        f64::from(z) + CENTER,
    ];
    crate::brain::vec::length_sqr(subtract(center, position)) < distance * distance
}

impl<C: PatrollerView> Goal<C> for LongDistancePatrolGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let on_cooldown = mob.game_time() < self.cooldown_until;
        mob.patrolling()
            && mob.target().is_none()
            && !mob.has_controlling_passenger()
            && mob.patrol_target().is_some()
            && !on_cooldown
    }

    fn tick(&mut self, mob: &mut C) {
        let leader = mob.patrol_leader();
        if !mob.navigation_done() {
            return;
        }
        let companions = mob.patrol_companions();
        let Some(patrol_target) = mob.patrol_target() else {
            return;
        };
        if mob.patrolling() && companions.is_empty() {
            mob.set_patrolling(false);
            return;
        }
        if leader && closer_to_center(patrol_target, mob.body().position(), ARRIVED) {
            mob.find_patrol_target();
            return;
        }
        let [x, y, z] = LongDistancePatrolGoal::step_target(mob, patrol_target);
        let speed = if leader {
            self.leader_speed
        } else {
            self.speed
        };
        if !mob.move_to([f64::from(x), f64::from(y), f64::from(z)], speed) {
            self.move_randomly(mob);
            self.cooldown_until = mob.game_time() + NAVIGATION_FAILED_COOLDOWN;
        } else if leader {
            for companion in companions {
                mob.set_companion_patrol_target(companion, [x, y, z]);
            }
        }
    }
}
