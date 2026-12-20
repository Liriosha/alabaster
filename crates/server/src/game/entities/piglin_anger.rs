use calcite_ai::brain::mobs::piglin::angered_by_player;

use super::mob::nether::is_piglin;
use crate::game::Game;
use crate::messages::ConnectionId;

const ANGER_REACH: f64 = 16.0;

impl Game {
    pub(in crate::game) fn anger_nearby_piglins(
        &mut self,
        origin: ConnectionId,
        only_if_seen: bool,
    ) {
        let Some(player) = self.player(origin) else {
            return;
        };
        let (level, id) = (player.level_index(), player.entity_id());
        let area = player.bounding_box(&self.shared).inflate([ANGER_REACH; 3]);
        let piglins: Vec<i32> = self.entities[level]
            .all()
            .filter(|entity| is_piglin(entity) && entity.bounding_box().intersects(&area))
            .map(|entity| entity.id)
            .collect();
        for piglin in piglins {
            self.think_now(level, piglin, |ctx| {
                angered_by_player(ctx, id, only_if_seen)
            });
        }
    }
}
