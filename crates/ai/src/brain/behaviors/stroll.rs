use crate::SwimmerView;
use crate::brain::behavior::{Conditions, Trigger};
use crate::brain::keys::WALK_TARGET;
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{MemoryStatus, PositionTracker, WalkTarget};
use crate::brain::vec::{add, block_of, normalize, subtract};
use crate::brain::view::BrainMob;
use crate::controls::Controlled;
use crate::goals::{air_and_water_pos, land_random_pos, random_swimmable_pos};
use crate::mob::MobView;
use crate::rotation::tick_start_view_vector;

const WALK_ABSENT: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::WalkTarget, MemoryStatus::ValueAbsent)];
const STROLL_HORIZONTAL: i32 = 10;
const STROLL_VERTICAL: i32 = 7;
const FLY_HEIGHT: i32 = -2;
const FLY_SPREAD: f64 = std::f32::consts::FRAC_PI_2 as f64;
const SWIM_TIERS: [[i32; 2]; 6] = [[1, 1], [3, 3], [5, 5], [6, 5], [7, 7], [10, 7]];
const CENTER: f64 = 0.5;

#[derive(Clone, Copy)]
enum Wander {
    Land {
        horizontal: i32,
        vertical: i32,
        from_water: bool,
    },
    Fly,
}

pub struct RandomStroll {
    speed: f32,
    wander: Wander,
}

impl RandomStroll {
    pub fn stroll(speed: f32) -> RandomStroll {
        RandomStroll::stroll_within(speed, STROLL_HORIZONTAL, STROLL_VERTICAL)
    }

    pub fn stroll_on_land(speed: f32, from_water: bool) -> RandomStroll {
        RandomStroll {
            speed,
            wander: Wander::Land {
                horizontal: STROLL_HORIZONTAL,
                vertical: STROLL_VERTICAL,
                from_water,
            },
        }
    }

    pub fn stroll_within(speed: f32, horizontal: i32, vertical: i32) -> RandomStroll {
        RandomStroll {
            speed,
            wander: Wander::Land {
                horizontal,
                vertical,
                from_water: true,
            },
        }
    }

    pub fn fly(speed: f32) -> RandomStroll {
        RandomStroll {
            speed,
            wander: Wander::Fly,
        }
    }
}

fn set_target<C: BrainMob>(mob: &mut C, target: Option<[f64; 3]>, speed: f32) {
    let walk = target.map(|pos| WalkTarget {
        target: PositionTracker::Block(block_of(pos)),
        speed,
        close_enough: 0,
    });
    mob.memories_mut().set_or_erase(WALK_TARGET, walk);
}

fn fly_target<C: MobView>(mob: &mut C) -> Option<[f64; 3]> {
    let [x, _, z] = tick_start_view_vector(mob.body());
    air_and_water_pos(
        mob,
        [STROLL_HORIZONTAL, STROLL_VERTICAL],
        FLY_HEIGHT,
        [x, z],
        FLY_SPREAD,
    )
}

impl<C: BrainMob> Trigger<C> for RandomStroll {
    fn conditions(&self) -> &Conditions {
        &WALK_ABSENT
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let target = match self.wander {
            Wander::Land {
                from_water: false, ..
            } if mob.in_water() => return false,
            Wander::Land {
                horizontal,
                vertical,
                ..
            } => land_random_pos(mob, horizontal, vertical),
            Wander::Fly => fly_target(mob),
        };
        set_target(mob, target, self.speed);
        true
    }
}

pub struct SwimStroll {
    speed: f32,
}

impl SwimStroll {
    pub fn new(speed: f32) -> SwimStroll {
        SwimStroll { speed }
    }
}

impl<C: BrainMob + SwimmerView> Trigger<C> for SwimStroll {
    fn conditions(&self) -> &Conditions {
        &WALK_ABSENT
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if !mob.in_water() {
            return false;
        }
        let target = swim_target(mob);
        set_target(mob, target, self.speed);
        true
    }
}

fn swim_target<C: BrainMob + SwimmerView>(mob: &mut C) -> Option<[f64; 3]> {
    let mut fallback: Option<[f64; 3]> = None;
    let mut target = None;
    for [horizontal, vertical] in SWIM_TIERS {
        target = match fallback {
            None => random_swimmable_pos(mob, horizontal, vertical),
            Some(fallback) => {
                let position = mob.body().position();
                let [x, y, z] = normalize(subtract(fallback, position));
                Some(add(
                    position,
                    [
                        x * f64::from(horizontal),
                        y * f64::from(vertical),
                        z * f64::from(horizontal),
                    ],
                ))
            }
        };
        let restrict = mob_restricted(mob, f64::from(horizontal));
        let Some(pos) = target else {
            return fallback;
        };
        if !mob.fluid_at(block_of(pos)) || restrict && !within_home_point(mob, pos) {
            return fallback;
        }
        fallback = Some(pos);
    }
    target
}

pub fn mob_restricted<C: MobView>(mob: &C, horizontal: f64) -> bool {
    let Some(home) = mob.home() else {
        return false;
    };
    let center = home.center.map(|axis| f64::from(axis) + CENTER);
    let [dx, dy, dz] = subtract(center, mob.body().position());
    let distance = f64::from(home.radius) + horizontal + 1.0;
    dx * dx + dy * dy + dz * dz < distance * distance
}

pub fn within_home_point<C: MobView>(mob: &C, point: [f64; 3]) -> bool {
    let Some(home) = mob.home() else {
        return true;
    };
    let center = home.center.map(|axis| f64::from(axis) + CENTER);
    let [dx, dy, dz] = subtract(center, point);
    dx * dx + dy * dy + dz * dz < f64::from(home.radius.wrapping_mul(home.radius))
}
