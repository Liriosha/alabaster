use super::entity::Entity;
use super::mob::{self, Temperament};
use crate::game::Game;
use crate::messages::ConnectionId;
use crate::physics::Aabb;

const FORGIVING_REACH: [f64; 3] = [32.0, 10.0, 32.0];

impl Game {
    pub(super) fn settle_loaded_anger(&self, level: usize, entity: &mut Entity) {
        if !mob::anger_unsettled(entity) {
            return;
        }
        let players = self.player_glimpses(level);
        let keepers = self.player_keepers(level);
        let strays = self.player_strays(level);
        let world = &self.shared.world;
        let temperament = Temperament {
            store: &self.entities[level],
            players: &players,
            keepers: &keepers,
            strays: &strays,
            game_time: world.levels[level].game_time(),
            difficulty: world.difficulty,
        };
        mob::settle_loaded_anger(entity, &temperament);
    }

    pub(super) fn settle_loaded_batch(&self, level: usize, entities: &mut [Entity]) {
        for entity in entities {
            self.settle_loaded_anger(level, entity);
        }
    }

    pub(in crate::game) fn settle_merged_anger(&mut self, level: usize, id: i32) {
        let Some(mut entity) = self.entities[level].take(id) else {
            return;
        };
        self.settle_loaded_anger(level, &mut entity);
        self.entities[level].restore(entity);
    }

    pub(in crate::game) fn forgive_dead_player(
        &mut self,
        level: usize,
        connection: ConnectionId,
        block: [i32; 3],
    ) {
        let Some(player) = self.player(connection).map(|player| player.uuid()) else {
            return;
        };
        let corner = block.map(f64::from);
        let area = Aabb::new(corner, corner.map(|axis| axis + 1.0)).inflate(FORGIVING_REACH);
        let store = &mut self.entities[level];
        for id in store.search(&area) {
            if let Some(entity) = store.get_mut(id) {
                mob::forgive_dead_player(entity, player);
            }
        }
    }
}
