use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::mob::MobView;
use crate::selector::Goal;

const TRADE_DISTANCE_SQR: f64 = 16.0;

pub trait TraderView: MobView {
    fn trading_player(&self) -> Option<i32>;

    fn stop_trading(&mut self);

    fn hurt_recently(&self) -> bool;
}

pub struct TradeWithPlayerGoal;

impl<C: TraderView> Goal<C> for TradeWithPlayerGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Jump, Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if mob.in_water() || !mob.body().on_ground() || mob.hurt_recently() {
            return false;
        }
        let Some(trader) = mob.trading_player().and_then(|id| mob.glimpse(id)) else {
            return false;
        };
        mob.distance_to_sqr(trader.position) <= TRADE_DISTANCE_SQR
    }

    fn start(&mut self, mob: &mut C) {
        mob.stop_navigation();
    }

    fn stop(&mut self, mob: &mut C) {
        mob.stop_trading();
    }
}

const FAR_STEP: f64 = 10.0;
const BLOCK_CENTER: f64 = 0.5;

pub trait WandererView: MobView {
    fn wander_target(&self) -> Option<[i32; 3]>;

    fn set_wander_target(&mut self, target: Option<[i32; 3]>);
}

pub struct WanderToPositionGoal {
    stop_distance: f64,
    speed_modifier: f64,
}

impl WanderToPositionGoal {
    pub fn new(stop_distance: f64, speed_modifier: f64) -> WanderToPositionGoal {
        WanderToPositionGoal {
            stop_distance,
            speed_modifier,
        }
    }
}

fn too_far(target: [i32; 3], position: [f64; 3], distance: f64) -> bool {
    let center = target.map(|axis| f64::from(axis) + BLOCK_CENTER);
    crate::brain::vec::length_sqr([
        center[0] - position[0],
        center[1] - position[1],
        center[2] - position[2],
    ]) >= distance * distance
}

impl<C: WandererView> Goal<C> for WanderToPositionGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let position = mob.body().position();
        mob.wander_target()
            .is_some_and(|target| too_far(target, position, self.stop_distance))
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_wander_target(None);
        mob.stop_navigation();
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(target) = mob.wander_target() else {
            return;
        };
        if !mob.navigation_done() {
            return;
        }
        let position = mob.body().position();
        let corner = target.map(f64::from);
        let destination = if too_far(target, position, FAR_STEP) {
            let direction = crate::brain::vec::normalize([
                corner[0] - position[0],
                corner[1] - position[1],
                corner[2] - position[2],
            ]);
            [0, 1, 2].map(|axis| direction[axis] * FAR_STEP + position[axis])
        } else {
            corner
        };
        mob.move_to(destination, self.speed_modifier);
    }
}
