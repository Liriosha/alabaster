use std::collections::HashMap;

use calcite_ai::brain::mobs::villager::{FarmBlock, WorkerView};
use calcite_random::RandomSource;

use super::Town;

pub const AIR: u32 = 0;
pub const WHEAT_SEEDS: u32 = 1;
pub const BONE_MEAL: u32 = 2;
pub const BREAD: u32 = 3;
pub const CARROT: u32 = 4;
pub const ITEM_NAMES: [&str; 5] = ["air", "wheat_seeds", "bone_meal", "bread", "carrot"];
pub const SLOTS: usize = 8;
const MAX_AGE: i32 = 7;
const PLANT_FLAGS: i32 = 3;
const GROW_FLAGS: i32 = 2;
const PLANTED_PITCH_BITS: u32 = 0x3f80_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Air,
    Farmland,
    Stone,
    Crop(i32),
}

pub struct Farm {
    pub blocks: HashMap<[i32; 3], Block>,
    pub inventory: [(u32, i32); SLOTS],
    pub tick_count: i32,
    pub griefing: bool,
    pub restocks: bool,
}

impl Default for Farm {
    fn default() -> Farm {
        Farm {
            blocks: HashMap::new(),
            inventory: [(AIR, 0); SLOTS],
            tick_count: 0,
            griefing: true,
            restocks: false,
        }
    }
}

impl Farm {
    pub fn block(&self, pos: [i32; 3]) -> Block {
        self.blocks.get(&pos).copied().unwrap_or(Block::Air)
    }
}

fn empty((item, count): (u32, i32)) -> bool {
    item == AIR || count <= 0
}

impl WorkerView for Town {
    fn mob_griefing(&self) -> bool {
        self.farm.griefing
    }

    fn tick_count(&self) -> i32 {
        self.farm.tick_count
    }

    fn farm_block(&self, pos: [i32; 3]) -> FarmBlock {
        match self.farm.block(pos) {
            Block::Crop(age) if age >= MAX_AGE => FarmBlock::RipeCrop,
            Block::Crop(_) => FarmBlock::GrowingCrop,
            Block::Air => {
                let [x, y, z] = pos;
                FarmBlock::Air {
                    farmland_below: self.farm.block([x, y - 1, z]) == Block::Farmland,
                }
            }
            Block::Farmland | Block::Stone => FarmBlock::Other,
        }
    }

    fn destroy_block(&mut self, pos: [i32; 3]) {
        self.farm.blocks.insert(pos, Block::Air);
        let [x, y, z] = pos;
        self.body
            .log
            .push(format!("destroyBlock {x} {y} {z} true {}", self.body.id));
    }

    fn has_farm_seeds(&self) -> bool {
        self.farm
            .inventory
            .iter()
            .any(|&(item, count)| count > 0 && (item == WHEAT_SEEDS || item == CARROT))
    }

    fn plant_seed(&mut self, pos: [i32; 3]) {
        let Some(slot) = self
            .farm
            .inventory
            .iter()
            .position(|&stack| !empty(stack) && (stack.0 == WHEAT_SEEDS || stack.0 == CARROT))
        else {
            return;
        };
        self.farm.blocks.insert(pos, Block::Crop(0));
        let [x, y, z] = pos;
        self.body
            .log
            .push(format!("setBlock {x} {y} {z} {PLANT_FLAGS}"));
        self.body
            .log
            .push(format!("sound {}", PLANTED_PITCH_BITS as i32));
        self.farm.inventory[slot].1 -= 1;
        if self.farm.inventory[slot].1 <= 0 {
            self.farm.inventory[slot] = (AIR, 0);
        }
    }

    fn bone_meal_count(&self) -> i32 {
        self.farm
            .inventory
            .iter()
            .filter(|&&(item, _)| item == BONE_MEAL)
            .map(|&(_, count)| count)
            .sum()
    }

    fn hold_bone_meal(&mut self, holding: bool) {
        self.body.log.push(format!(
            "hold mainhand {}",
            if holding { "bone_meal" } else { "air" }
        ));
    }

    fn bone_meal_crop(&mut self, pos: [i32; 3]) -> bool {
        let Some(slot) = self
            .farm
            .inventory
            .iter()
            .position(|&(item, count)| item == BONE_MEAL && count > 0)
        else {
            return false;
        };
        let Block::Crop(age) = self.farm.block(pos) else {
            return false;
        };
        if age >= MAX_AGE {
            return false;
        }
        let grown = (age + 2 + self.level_random.next_int_bounded(4)).min(MAX_AGE);
        self.farm.blocks.insert(pos, Block::Crop(grown));
        let [x, y, z] = pos;
        self.body
            .log
            .push(format!("setBlock {x} {y} {z} {GROW_FLAGS}"));
        self.farm.inventory[slot].1 -= 1;
        true
    }

    fn level_event(&mut self, event: i32, [x, y, z]: [i32; 3], _data: i32) {
        self.body
            .log
            .push(format!("levelEvent {event} {x} {y} {z}"));
    }

    fn play_work_sound(&mut self) {
        self.body.log.push("work sound".to_owned());
    }

    fn should_restock(&mut self) -> bool {
        self.farm.restocks
    }

    fn restock(&mut self) {
        self.body.log.push("restock".to_owned());
    }

    fn compost_at_job_site(&mut self) {
        self.body.log.push("workstation".to_owned());
    }
}
