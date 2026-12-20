use calcite_protocol::play;

use super::{Game, send};
use crate::messages::ConnectionId;

impl Game {
    pub(super) fn set_view_distance(&mut self, distance: i32) {
        self.broadcast_all(&play::set_chunk_cache_radius(distance));
        let mut changed = false;
        for level in &mut self.shared.world.levels {
            changed |= level.chunk_map.set_view_distance(distance);
        }
        if !changed {
            return;
        }
        let players: Vec<ConnectionId> = self.in_game().map(|(id, _)| id).collect();
        for id in players {
            self.with_player(id, |player, commands, shared| {
                player.update_chunks(commands, shared)
            });
        }
    }

    pub(super) fn set_simulation_distance(&mut self, distance: i32) {
        self.broadcast_all(&play::set_simulation_distance(distance));
        for level in &mut self.shared.world.levels {
            level.chunk_map.set_simulation_distance(distance);
        }
    }

    fn broadcast_all(&self, packet: &[u8]) {
        for (id, _) in self.in_game() {
            send(&self.peers[&id].commands, packet.to_vec());
        }
    }
}
