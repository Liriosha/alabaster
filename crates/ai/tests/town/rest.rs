use std::collections::HashMap;

use calcite_ai::brain::behaviors::{DoorUser, DoorUserView, PathStep, java_shuffle};
use calcite_ai::brain::keys::LAST_WOKEN;
use calcite_ai::brain::mobs::villager::RestView;
use calcite_ai::brain::{BrainView, MemoryKind};
use calcite_random::{LegacyRandom, RandomSource};

use super::{HOME, Town};

pub const VILLAGER_KIND: u32 = 1;
pub const PIG_KIND: u32 = 2;
pub const PIG: i32 = 40;
const DOOR_FLAGS: i32 = 10;
const SLEEP_HEIGHT: f64 = 0.6875;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestBlock {
    Air,
    Stone,
    Door(bool),
    Bed(bool),
}

pub struct Rest {
    pub blocks: HashMap<[i32; 3], RestBlock>,
    pub paths: HashMap<i32, (Vec<[i32; 3]>, usize)>,
    pub passenger: bool,
    pub shuffle: LegacyRandom,
}

impl Default for Rest {
    fn default() -> Rest {
        Rest {
            blocks: HashMap::new(),
            paths: HashMap::new(),
            passenger: false,
            shuffle: LegacyRandom::new(0),
        }
    }
}

impl Rest {
    pub fn block(&self, pos: [i32; 3]) -> RestBlock {
        self.blocks.get(&pos).copied().unwrap_or(if pos[1] < 0 {
            RestBlock::Stone
        } else {
            RestBlock::Air
        })
    }
}

impl Town {
    pub fn set_rest_block(&mut self, pos: [i32; 3], block: RestBlock) {
        self.rest.blocks.insert(pos, block);
        match block {
            RestBlock::Bed(occupied) => {
                self.beds.insert(pos, occupied);
            }
            _ => {
                self.beds.remove(&pos);
            }
        }
    }
}

impl DoorUserView for Town {
    fn door_user(&self) -> DoorUser {
        DoorUser {
            kind: VILLAGER_KIND,
            position: self.body.position,
        }
    }

    fn nearby_door_user(&self, id: i32) -> Option<DoorUser> {
        if id == PIG {
            return Some(DoorUser {
                kind: PIG_KIND,
                position: [0.0; 3],
            });
        }
        self.townie(id).map(|townie| DoorUser {
            kind: VILLAGER_KIND,
            position: townie.position,
        })
    }

    fn path_step(&self) -> Option<PathStep> {
        self.path_step_of(self.body.id)
    }

    fn path_step_of(&self, id: i32) -> Option<PathStep> {
        let townie = self.townie(id)?;
        if !townie.mind.memories.has(MemoryKind::Path) {
            return None;
        }
        let (nodes, index) = self.rest.paths.get(&id)?;
        let previous = (*index > 0).then(|| nodes[index - 1]);
        Some(PathStep {
            previous,
            next: nodes.get(*index).copied(),
        })
    }

    fn mob_door_open(&self, pos: [i32; 3]) -> Option<bool> {
        match self.rest.block(pos) {
            RestBlock::Door(open) => Some(open),
            _ => None,
        }
    }

    fn set_mob_door_open(&mut self, pos: [i32; 3], open: bool) {
        if self.mob_door_open(pos) != Some(!open) {
            return;
        }
        self.set_rest_block(pos, RestBlock::Door(open));
        let [x, y, z] = pos;
        self.body
            .log
            .push(format!("setBlock {x} {y} {z} {DOOR_FLAGS}"));
        let pitch = self.level_random.next_float() * 0.1 + 0.9;
        self.body
            .log
            .push(format!("sound {}", pitch.to_bits() as i32));
    }
}

impl RestView for Town {
    fn passenger(&self) -> bool {
        self.rest.passenger
    }

    fn start_sleeping(&mut self, [x, y, z]: [i32; 3]) -> bool {
        let bed = matches!(self.rest.block([x, y, z]), RestBlock::Bed(_));
        self.body.log.push(format!("sleep {x},{y},{z} {bed}"));
        if bed {
            self.body.sleeping = true;
            self.body.position = [
                f64::from(x) + 0.5,
                f64::from(y) + SLEEP_HEIGHT,
                f64::from(z) + 0.5,
            ];
        }
        bed
    }

    fn stop_sleeping(&mut self) {
        self.body.sleeping = false;
        self.body.log.push("wake".to_owned());
        let time = self.time;
        self.memories_mut().set(LAST_WOKEN, time);
    }

    fn homes_around(&mut self, radius: i32) -> Vec<([i32; 3], i32)> {
        let center = self.body.block();
        let range = self.kinds[&HOME].valid_range;
        self.in_range(center, radius, |poi| poi.kind == HOME)
            .into_iter()
            .map(|poi| (poi.pos, range))
            .collect()
    }

    fn sky_visible(&self, [x, y, z]: [i32; 3]) -> bool {
        (x * 3 + z * 5 + y).rem_euclid(4) != 0
    }

    fn can_stand_on(&self, pos: [i32; 3]) -> bool {
        self.rest.block(pos) == RestBlock::Stone
    }

    fn fits(&self) -> bool {
        let [x, y, z] = self.body.block();
        let mut blocks = (x - 1..=x + 1).flat_map(|bx| {
            (y - 1..=y + 2).flat_map(move |by| (z - 1..=z + 1).map(move |bz| [bx, by, bz]))
        });
        !blocks.any(|pos| self.rest.block(pos) == RestBlock::Stone && self.body.touches_block(pos))
    }

    fn shuffle_blocks(&mut self, blocks: &mut [[i32; 3]]) {
        java_shuffle(blocks, &mut self.rest.shuffle);
    }

    fn jumpable_bed(&self, pos: [i32; 3]) -> bool {
        matches!(self.rest.block(pos), RestBlock::Bed(_))
    }

    fn jump(&mut self) {
        self.body.log.push("jump".to_owned());
    }
}
