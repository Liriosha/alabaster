use crate::physics::Aabb;
use crate::world::crafter::Crafted;

use super::Game;

const REACH: f64 = 17.0;

impl Game {
    pub(super) fn crafter_crafted(&mut self, level: usize, crafted: Crafted) {
        let [x, y, z] = crafted.pos.map(|axis| f64::from(axis) + 0.5);
        let half = REACH / 2.0;
        let area = Aabb::new(
            [x - half, y - half, z - half],
            [x + half, y + half, z + half],
        );
        for id in self.players_touching(level, &area) {
            let mut others = Vec::new();
            self.with_arena(id, &mut others, |player, arena| {
                player.trigger_crafter_recipe_crafted(crafted.recipe, &crafted.ingredients, arena)
            });
            self.broadcast_from(id, &others);
            self.flush_signals(id);
        }
    }
}
