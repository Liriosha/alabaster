use calcite_protocol::play;

use crate::game::Game;
use crate::game::entities::minecart;
use crate::world::block_entities::Spawner;
use crate::world::interaction::block_center;
use crate::world::spawner::{DELAY_EVENT, SpawnerNotes};

const BLOCK_SPAWNER: &str = "net.minecraft.world.level.block.entity.SpawnerBlockEntity$1";
const CART_SPAWNER: &str = "net.minecraft.world.entity.vehicle.minecart.MinecartSpawner$1";

#[derive(Clone, Copy)]
pub enum SpawnerOwner {
    Block([i32; 3]),
    Cart(i32),
}

pub struct DepartedCart {
    level: usize,
    id: i32,
    position: [f64; 3],
    spawner: Box<Spawner>,
}

impl DepartedCart {
    pub fn new(level: usize, id: i32, position: [f64; 3], spawner: Box<Spawner>) -> DepartedCart {
        DepartedCart {
            level,
            id,
            position,
            spawner,
        }
    }

    fn is(&self, level: usize, id: i32) -> bool {
        self.level == level && self.id == id
    }
}

impl SpawnerOwner {
    pub fn class_name(self) -> &'static str {
        match self {
            SpawnerOwner::Block(_) => BLOCK_SPAWNER,
            SpawnerOwner::Cart(_) => CART_SPAWNER,
        }
    }
}

impl Game {
    pub(super) fn owned_spawner(&self, level: usize, owner: SpawnerOwner) -> Option<&Spawner> {
        match owner {
            SpawnerOwner::Block(pos) => self.shared.world.levels[level].spawner(pos),
            SpawnerOwner::Cart(id) => match self.entities[level].get(id) {
                Some(entity) => minecart::state(entity)?.spawner.as_deref(),
                None => self
                    .departed_cart
                    .as_ref()
                    .filter(|departed| departed.is(level, id))
                    .map(|departed| &*departed.spawner),
            },
        }
    }

    fn cart_spawner_mut(&mut self, level: usize, id: i32) -> Option<&mut Spawner> {
        match self.entities[level].get_mut(id) {
            Some(entity) => minecart::state_mut(entity)?.spawner.as_deref_mut(),
            None => self
                .departed_cart
                .as_mut()
                .filter(|departed| departed.is(level, id))
                .map(|departed| &mut *departed.spawner),
        }
    }

    fn cart_position(&self, level: usize, id: i32) -> Option<[f64; 3]> {
        match self.entities[level].get(id) {
            Some(entity) => Some(entity.body.position),
            None => self
                .departed_cart
                .as_ref()
                .filter(|departed| departed.is(level, id))
                .map(|departed| departed.position),
        }
    }

    pub(in crate::game) fn tick_departed_spawner(&mut self, departed: DepartedCart) {
        let (level, id) = (departed.level, departed.id);
        self.departed_cart = Some(departed);
        self.tick_cart_spawner(level, id);
        self.departed_cart = None;
    }

    pub(super) fn delay_owned_spawner(&mut self, level: usize, owner: SpawnerOwner) {
        let id = match owner {
            SpawnerOwner::Block(pos) => {
                self.shared.world.levels[level].delay_spawner(pos);
                return;
            }
            SpawnerOwner::Cart(id) => id,
        };
        let mut random = self.shared.world.levels[level].random.clone();
        let mut notes = SpawnerNotes::default();
        let Some(spawner) = self.cart_spawner_mut(level, id) else {
            return;
        };
        spawner.delay(&mut random, &mut notes);
        self.shared.world.levels[level].random = random;
        self.cart_spawner_noted(level, id, &notes);
    }

    pub(in crate::game) fn tick_cart_spawner(&mut self, level: usize, id: i32) {
        let Some(position) = self.cart_position(level, id) else {
            return;
        };
        let pos = position.map(|axis| axis.floor() as i32);
        let Some(range) = self
            .owned_spawner(level, SpawnerOwner::Cart(id))
            .map(Spawner::near_player_range)
        else {
            return;
        };
        self.update_block_entity_rules(level);
        if !self.shared.world.levels[level].spawner_may_tick(block_center(pos), range) {
            return;
        }
        let mut random = self.shared.world.levels[level].random.clone();
        let mut notes = SpawnerNotes::default();
        let Some(spawner) = self.cart_spawner_mut(level, id) else {
            return;
        };
        let spawn = spawner.tick_to_spawn(&mut random, &mut notes);
        self.shared.world.levels[level].random = random;
        self.cart_spawner_noted(level, id, &notes);
        if spawn {
            self.fire_spawner(level, SpawnerOwner::Cart(id), pos);
        }
    }

    fn cart_spawner_noted(&mut self, level: usize, id: i32, notes: &SpawnerNotes) {
        if notes.delayed {
            self.send_to_entity_trackers(level, id, &play::entity_event(id, DELAY_EVENT));
        }
    }
}
