use calcite_ai::brain::mobs::sniffer::{
    DIGGING, FEELING_HAPPY, IDLING, RISING, SCENTING, SEARCHING, SNIFFING, SnifferView,
};

use super::world::{World, grass_column};

pub const SNIFFER_KIND: u32 = 9;
pub const TORCHFLOWER_SEEDS: u32 = 6;
const ON_POS_OFFSET: f32 = 1.0e-5;
const OVERWORLD: &str = "minecraft:overworld";

#[derive(Default)]
pub struct Burrow {
    pub on: bool,
    pub state: i32,
}

pub fn state_name(state: i32) -> &'static str {
    match state {
        IDLING => "IDLING",
        FEELING_HAPPY => "FEELING_HAPPY",
        SCENTING => "SCENTING",
        SNIFFING => "SNIFFING",
        SEARCHING => "SEARCHING",
        DIGGING => "DIGGING",
        RISING => "RISING",
        _ => "OTHER",
    }
}

impl SnifferView for World {
    fn sniffer_state(&self) -> i32 {
        self.thinking.burrow.state
    }

    fn transition_to(&mut self, state: i32) {
        self.thinking.burrow.state = state;
        self.events
            .push(format!("transition {}", state_name(state)));
    }

    fn passenger(&self) -> bool {
        false
    }

    fn diggable(&self, [x, y, z]: [i32; 3]) -> bool {
        self.grassy && y == -1 && grass_column(x, z) && !self.eaten.contains(&[x, y, z])
    }

    fn within_border(&self, _block: [i32; 3]) -> bool {
        true
    }

    fn on_pos(&self) -> [i32; 3] {
        let [x, y, z] = self.body.position;
        [
            x.floor() as i32,
            (y - f64::from(ON_POS_OFFSET)).floor() as i32,
            z.floor() as i32,
        ]
    }
}
