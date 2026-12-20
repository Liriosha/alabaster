use calcite_ai::{Grazed, GrazerView};

use super::world::{BLOCK_CLIENTS, GRASS_EVENT, World, grass_column};

const EAT_EVENT: u8 = 10;

impl GrazerView for World {
    fn edible(&self, _block: [i32; 3]) -> bool {
        false
    }

    fn grass(&self, block: [i32; 3]) -> bool {
        self.grassy
            && block[1] == -1
            && grass_column(block[0], block[2])
            && !self.eaten.contains(&block)
    }

    fn start_eating(&mut self) {
        self.events.push(format!("event {EAT_EVENT}"));
    }

    fn graze(&mut self, [x, y, z]: [i32; 3], grazed: Grazed) {
        if grazed == Grazed::Grass {
            self.events
                .push(format!("levelEvent {GRASS_EVENT} {x} {y} {z}"));
            self.events
                .push(format!("setBlock {x} {y} {z} {BLOCK_CLIENTS}"));
            self.eaten.insert([x, y, z]);
        }
        self.events.push("ate".to_owned());
    }
}
