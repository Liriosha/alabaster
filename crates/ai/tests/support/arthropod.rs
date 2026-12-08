use calcite_ai::{LeaperView, MobView, SilverfishView, SpiderView};

use super::world::{Placed, World};

impl World {
    fn record_block(&mut self, [x, y, z]: [i32; 3], placed: Placed, event: String) {
        self.hunt.blocks.insert([x, y, z], placed);
        self.body.solids.insert([x, y, z], placed != Placed::Air);
        self.events.push(event);
    }
}

impl SilverfishView for World {
    fn mob_griefing(&self) -> bool {
        !self.hunt.no_griefing
    }

    fn look_for_friends(&self) -> i32 {
        self.hunt.look_for_friends
    }

    fn set_look_for_friends(&mut self, ticks: i32) {
        self.hunt.look_for_friends = ticks;
    }

    fn is_infested(&self, block: [i32; 3]) -> bool {
        self.hunt.blocks.get(&block) == Some(&Placed::Infested)
    }

    fn wake_friend(&mut self, [x, y, z]: [i32; 3], griefing: bool) {
        if griefing {
            let id = self.id();
            self.record_block(
                [x, y, z],
                Placed::Air,
                format!("destroyBlock {x} {y} {z} true {id}"),
            );
        } else {
            self.record_block([x, y, z], Placed::Stone, format!("setBlock {x} {y} {z} 3"));
        }
    }

    fn is_host_block(&self, block: [i32; 3]) -> bool {
        match self.hunt.blocks.get(&block) {
            Some(placed) => *placed == Placed::Stone,
            None => self.stone(block),
        }
    }

    fn merge_into(&mut self, [x, y, z]: [i32; 3]) {
        self.record_block(
            [x, y, z],
            Placed::Infested,
            format!("setBlock {x} {y} {z} 3"),
        );
        self.events.push("event 20".to_owned());
        self.events.push("discard".to_owned());
    }
}

impl LeaperView for World {
    fn delta_movement(&self) -> [f64; 3] {
        if self.hunt.skulk.on {
            self.body.delta
        } else {
            self.hunt.delta
        }
    }

    fn set_delta_movement(&mut self, delta: [f64; 3]) {
        if self.hunt.skulk.on {
            self.body.delta = delta;
        } else {
            self.hunt.delta = delta;
        }
    }
}

impl SpiderView for World {
    fn is_vehicle(&self) -> bool {
        self.hunt.vehicle
    }

    fn light_magic_value(&self) -> f32 {
        self.hunt.light
    }
}
