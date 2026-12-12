use calcite_ai::brain::sensors::ItemSeer;
use calcite_ai::{
    CombatView, Controlled, PANDA_ROLLING, PANDA_SITTING, PANDA_SNEEZING, PandaGene, PandaView,
};

use super::world::World;

pub const GENES: [PandaGene; 7] = [
    PandaGene::Normal,
    PandaGene::Lazy,
    PandaGene::Worried,
    PandaGene::Playful,
    PandaGene::Brown,
    PandaGene::Weak,
    PandaGene::Aggressive,
];
const SNEEZE_TICKS: i32 = 20;
const ROLL_TICKS: i32 = 32;
const STALK_HEIGHT: i32 = 2;

#[derive(Default)]
pub struct Grove {
    pub on: bool,
    pub flags: u8,
    pub gene: usize,
    pub unhappy: i32,
    pub eating: bool,
    pub thunder: bool,
    pub holding: bool,
    pub item_ready: bool,
    pub look_at: Option<i32>,
    pub got_bamboo: bool,
    pub did_bite: bool,
    pub sneeze: i32,
    pub roll: i32,
}

impl Grove {
    pub fn bite(&mut self) {
        if self.on && GENES[self.gene] != PandaGene::Aggressive {
            self.did_bite = true;
        }
    }
}

pub fn bamboo(x: i32, z: i32) -> bool {
    x.wrapping_mul(17)
        .wrapping_add(z.wrapping_mul(5))
        .rem_euclid(331)
        == 3
}

impl World {
    pub fn bamboo_stalk(&self, [x, y, z]: [i32; 3]) -> bool {
        self.hunt.grove.on && y == STALK_HEIGHT && bamboo(x, z)
    }

    pub fn pause_panda_controls(&mut self) {
        if self.hunt.grove.on {
            self.controls.move_paused = !self.can_perform_action();
        }
    }

    pub fn panda_after(&mut self) {
        if self.worried() {
            if self.hunt.grove.thunder {
                self.hunt.grove.flags |= PANDA_SITTING;
                self.hunt.grove.eating = false;
            } else if !self.hunt.grove.eating {
                self.hunt.grove.flags &= !PANDA_SITTING;
            }
        }
        if self.target().is_none() {
            self.hunt.grove.got_bamboo = false;
            self.hunt.grove.did_bite = false;
        }
        let grove = &mut self.hunt.grove;
        if grove.unhappy > 0 {
            grove.unhappy -= 1;
        }
        if grove.flags & PANDA_SNEEZING != 0 {
            grove.sneeze += 1;
            if grove.sneeze > SNEEZE_TICKS {
                grove.flags &= !PANDA_SNEEZING;
                grove.sneeze = 0;
            }
        }
        if grove.flags & PANDA_ROLLING != 0 {
            grove.roll += 1;
            if grove.roll > ROLL_TICKS {
                grove.flags &= !PANDA_ROLLING;
            }
        } else {
            grove.roll = 0;
        }
        if grove.flags & PANDA_SITTING != 0 {
            self.body.set_x_rot(0.0);
        }
    }
}

impl PandaView for World {
    fn panda_flags(&self) -> u8 {
        self.hunt.grove.flags
    }

    fn set_panda_flag(&mut self, flag: u8, on: bool) {
        let flags = self.hunt.grove.flags;
        self.hunt.grove.flags = if on { flags | flag } else { flags & !flag };
    }

    fn panda_variant(&self) -> PandaGene {
        GENES[self.hunt.grove.gene]
    }

    fn unhappy_counter(&self) -> i32 {
        self.hunt.grove.unhappy
    }

    fn set_unhappy_counter(&mut self, ticks: i32) {
        self.hunt.grove.unhappy = ticks;
    }

    fn eating(&self) -> bool {
        self.hunt.grove.eating
    }

    fn thundering(&self) -> bool {
        self.hunt.grove.thunder
    }

    fn holding_item(&self) -> bool {
        self.hunt.grove.holding
    }

    fn edible_items(&self, inflate: f64) -> Vec<i32> {
        if !self.hunt.grove.item_ready {
            return Vec::new();
        }
        self.items_near([inflate; 3])
            .into_iter()
            .map(|item| item.id)
            .collect()
    }

    fn drop_held_item(&mut self) {
        self.hunt.grove.holding = false;
        self.events.push("drop".to_owned());
    }

    fn is_bamboo(&self, block: [i32; 3]) -> bool {
        self.bamboo_stalk(block)
    }

    fn is_air(&self, block: [i32; 3]) -> bool {
        !self.stone(block) && !self.bamboo_stalk(block)
    }

    fn panda_look_at(&self) -> Option<i32> {
        self.hunt.grove.look_at
    }

    fn set_panda_look_at(&mut self, look_at: Option<i32>) {
        self.hunt.grove.look_at = look_at;
    }

    fn got_bamboo_or_bit(&self) -> bool {
        self.hunt.grove.got_bamboo || self.hunt.grove.did_bite
    }
}
