use calcite_ai::{Controlled, MobView, PhantomPhase, PhantomView};

use super::world::World;
use super::{bits, obstacle};

const SEA_LEVEL: i32 = 63;
const MIN_Y: i32 = -64;
const HEIGHT: i32 = 384;
const BITE_EVENT: i32 = 1039;

#[derive(Default)]
pub struct Night {
    pub phase: PhantomPhase,
    pub anchor: Option<[i32; 3]>,
    pub move_target: [f64; 3],
    pub cat: bool,
}

impl PhantomView for World {
    fn phase(&self) -> PhantomPhase {
        self.hunt.night.phase
    }

    fn set_phase(&mut self, phase: PhantomPhase) {
        self.hunt.night.phase = phase;
    }

    fn anchor(&self) -> Option<[i32; 3]> {
        self.hunt.night.anchor
    }

    fn set_anchor(&mut self, anchor: [i32; 3]) {
        self.hunt.night.anchor = Some(anchor);
    }

    fn move_target(&self) -> [f64; 3] {
        self.hunt.night.move_target
    }

    fn set_move_target(&mut self, target: [f64; 3]) {
        self.hunt.night.move_target = target;
    }

    fn sea_level(&self) -> i32 {
        SEA_LEVEL
    }

    fn motion_blocking_height(&self, x: i32, z: i32) -> i32 {
        i32::from(obstacle(x, z) == 0)
    }

    fn empty_block(&self, [x, y, z]: [i32; 3]) -> bool {
        if !(MIN_Y..MIN_Y + HEIGHT).contains(&y) {
            return true;
        }
        match y {
            ..=-1 => false,
            0 => obstacle(x, z) != 0,
            _ => true,
        }
    }

    fn play_swoop_sound(&mut self, pitch: f32) {
        self.events.push(format!("swoop {}", bits(pitch)));
    }

    fn bite_event(&mut self) {
        let [x, y, z] = self.body().block_position();
        self.events
            .push(format!("levelEvent {BITE_EVENT} {x} {y} {z}"));
    }

    fn horizontal_collision(&self) -> bool {
        self.hunt.collision
    }

    fn hurt_recently(&self) -> bool {
        self.hunt.hurt_recently
    }

    fn scare_cats(&mut self) -> bool {
        self.hunt.night.cat
    }

    fn set_delta_movement(&mut self, delta: [f64; 3]) {
        self.body.delta = delta;
    }
}
