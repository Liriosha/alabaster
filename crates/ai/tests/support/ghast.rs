use calcite_ai::{Controlled, GhastView, MobView};

use super::obstacle;
use super::world::{World, bits64};

const FIREBALL_SPEED: f64 = 0.1;
const NEAR: f64 = 1.0e-5f32 as f64;
const MIN_Y: i32 = -64;

fn normalize([x, y, z]: [f64; 3]) -> [f64; 3] {
    let length = (x * x + y * y + z * z).sqrt();
    if length < NEAR {
        [0.0; 3]
    } else {
        [x / length, y / length, z / length]
    }
}

impl GhastView for World {
    fn silent(&self) -> bool {
        self.hunt.silent
    }

    fn set_charging(&mut self, charging: bool) {
        self.events.push(format!("charging {charging}"));
    }

    fn level_event(&mut self, event: i32) {
        let [x, y, z] = self.body().block_position();
        self.events.push(format!("levelEvent {event} {x} {y} {z}"));
    }

    fn shoot_large_fireball(&mut self, _position: [f64; 3], direction: [f64; 3]) {
        let [x, y, z] = normalize(direction).map(|axis| axis * FIREBALL_SPEED);
        self.events
            .push(format!("spawn {} {} {}", bits64(x), bits64(y), bits64(z)));
    }

    fn motion_blocking_height(&self, x: i32, z: i32) -> i32 {
        i32::from(obstacle(x, z) == 0)
    }

    fn min_y(&self) -> i32 {
        MIN_Y
    }

    fn clear_flight(&self, _travel: [f64; 3], _careful: bool) -> bool {
        true
    }

    fn air(&self, _block: [i32; 3]) -> bool {
        true
    }

    fn stop_in_place(&mut self) {}
}
