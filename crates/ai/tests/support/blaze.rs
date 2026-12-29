use calcite_ai::{BlazeView, Controlled, MobView};

use super::world::{World, bits64};

const FIREBALL_SPEED: f64 = 0.1;
const NEAR: f64 = 1.0e-5f32 as f64;
const SHOOT_EVENT: i32 = 1018;

fn normalize([x, y, z]: [f64; 3]) -> [f64; 3] {
    let length = (x * x + y * y + z * z).sqrt();
    if length < NEAR {
        [0.0; 3]
    } else {
        [x / length, y / length, z / length]
    }
}

impl BlazeView for World {
    fn silent(&self) -> bool {
        self.hunt.silent
    }

    fn set_charged(&mut self, charged: bool) {
        self.hunt.charged = charged;
    }

    fn shoot_sound(&mut self) {
        let [x, y, z] = self.body().block_position();
        self.events
            .push(format!("levelEvent {SHOOT_EVENT} {x} {y} {z}"));
    }

    fn shoot_small_fireball(&mut self, direction: [f64; 3]) {
        let [x, y, z] = normalize(direction).map(|axis| axis * FIREBALL_SPEED);
        self.events
            .push(format!("spawn {} {} {}", bits64(x), bits64(y), bits64(z)));
    }
}
