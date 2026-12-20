use super::dolphin::motion_step;
use crate::controls::Controlled;
use crate::flags::Flags;
use crate::mob::{Glimpse, MotionView};
use crate::selector::{Goal, adjusted_tick_delay};

const SEARCH_INFLATE: f64 = 5.0;
const RECALC_TICKS: i32 = 10;
const BEHIND_SPEED: f32 = 0.015;
const ALONG_SPEED: f32 = 0.01;
const ALONG_STEPS: i32 = 10;
const CLOSE_DISTANCE: f32 = 4.0;
const FAR_DISTANCE: f32 = 12.0;
const NAVIGATION_SPEED: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ridden {
    Boats,
    Nautiluses,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rider {
    pub glimpse: Glimpse,
    pub passenger: bool,
    pub moved_recently: bool,
}

pub trait RiddenFollowerView: MotionView {
    fn controlling_riders(&self, ridden: Ridden, inflate: f64) -> Vec<Rider>;

    fn rider(&self, id: i32) -> Option<Rider>;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Approach {
    Behind,
    Along,
}

pub struct FollowPlayerRiddenEntityGoal {
    ridden: Ridden,
    following: Option<Rider>,
    time_to_recalc_path: i32,
    approach: Approach,
}

impl FollowPlayerRiddenEntityGoal {
    pub fn new(ridden: Ridden) -> FollowPlayerRiddenEntityGoal {
        FollowPlayerRiddenEntityGoal {
            ridden,
            following: None,
            time_to_recalc_path: 0,
            approach: Approach::Behind,
        }
    }

    fn following_now<C: RiddenFollowerView>(&self, mob: &C) -> Option<Rider> {
        let following = self.following?;
        Some(mob.rider(following.glimpse.id).unwrap_or(following))
    }

    fn distance_to<C: RiddenFollowerView>(mob: &C, rider: &Rider) -> f32 {
        let [x, y, z] = mob.body().position();
        let [rx, ry, rz] = rider.glimpse.position;
        let (xd, yd, zd) = ((x - rx) as f32, (y - ry) as f32, (z - rz) as f32);
        f64::from(xd * xd + yd * yd + zd * zd).sqrt() as f32
    }

    fn recalculate<C: RiddenFollowerView>(&mut self, mob: &mut C, rider: &Rider) {
        let [x, y, z] = rider.glimpse.position.map(|axis| axis.floor() as i32);
        let [dx, dz] = motion_step(rider.glimpse.rotation[0]);
        match self.approach {
            Approach::Behind => {
                let behind = [x - dx, y - 1, z - dz].map(f64::from);
                mob.move_to(behind, NAVIGATION_SPEED);
                if Self::distance_to(mob, rider) < CLOSE_DISTANCE {
                    self.time_to_recalc_path = 0;
                    self.approach = Approach::Along;
                }
            }
            Approach::Along => {
                let ahead = [x + dx * ALONG_STEPS, y - 1, z + dz * ALONG_STEPS].map(f64::from);
                mob.move_to(ahead, NAVIGATION_SPEED);
                if Self::distance_to(mob, rider) > FAR_DISTANCE {
                    self.time_to_recalc_path = 0;
                    self.approach = Approach::Behind;
                }
            }
        }
    }
}

impl<C: RiddenFollowerView> Goal<C> for FollowPlayerRiddenEntityGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if self
            .following_now(mob)
            .is_some_and(|rider| rider.moved_recently)
        {
            return true;
        }
        mob.controlling_riders(self.ridden, SEARCH_INFLATE)
            .iter()
            .any(|rider| rider.moved_recently)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.following_now(mob)
            .is_some_and(|rider| rider.passenger && rider.moved_recently)
    }

    fn is_interruptable(&self) -> bool {
        true
    }

    fn start(&mut self, mob: &mut C) {
        if let Some(&rider) = mob.controlling_riders(self.ridden, SEARCH_INFLATE).first() {
            self.following = Some(rider);
        }
        self.time_to_recalc_path = 0;
        self.approach = Approach::Behind;
    }

    fn stop(&mut self, _mob: &mut C) {
        self.following = None;
    }

    fn tick(&mut self, mob: &mut C) {
        let speed = if self.approach == Approach::Along {
            ALONG_SPEED
        } else {
            BEHIND_SPEED
        };
        mob.move_relative(speed);
        mob.move_self();
        self.time_to_recalc_path -= 1;
        if self.time_to_recalc_path > 0 {
            return;
        }
        self.time_to_recalc_path = adjusted_tick_delay(false, RECALC_TICKS);
        if let Some(rider) = self.following_now(mob) {
            self.recalculate(mob, &rider);
        }
    }
}
