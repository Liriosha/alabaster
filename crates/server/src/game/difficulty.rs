use calcite_protocol::play;

use super::entities::Behavior;
use super::entities::mob::settle_bow_interval;
use super::{Game, send};
use crate::log;
use crate::messages::ConnectionId;

const GAME_MASTER_LEVEL: u8 = 2;
const DIFFICULTY_KEYS: [&str; 4] = ["peaceful", "easy", "normal", "hard"];

impl Game {
    pub(in crate::game) fn change_difficulty(&mut self, difficulty: u8) {
        let old = self.shared.difficulty();
        for level in &mut self.entities {
            for entity in level.all_mut() {
                if let Behavior::Mob(mob) = &mut entity.behavior {
                    settle_bow_interval(mob, old);
                }
            }
        }
        self.shared.set_difficulty(difficulty);
        let packet = play::change_difficulty(
            self.shared.difficulty(),
            self.shared.world.data.difficulty_locked,
        );
        for (id, _) in self.in_game() {
            send(&self.peers[&id].commands, packet.clone());
        }
    }

    pub(in crate::game) fn request_difficulty(&mut self, id: ConnectionId, difficulty: u8) {
        if !self.is_game_master(id) {
            let name = self
                .player(id)
                .map(|player| player.profile.name.clone())
                .unwrap_or_default();
            let key = DIFFICULTY_KEYS[usize::from(difficulty)];
            log::warn(&format!(
                "Player {name} tried to change difficulty to translation{{key='options.difficulty.{key}', args=[]}} without required permissions"
            ));
            return;
        }
        if !self.shared.world.data.difficulty_locked {
            self.change_difficulty(difficulty);
        }
    }

    pub(in crate::game) fn request_difficulty_lock(&mut self, id: ConnectionId, locked: bool) {
        if !self.is_game_master(id) {
            return;
        }
        self.shared.world.data.difficulty_locked = locked;
        let packet = play::change_difficulty(self.shared.difficulty(), locked);
        for (other, _) in self.in_game() {
            send(&self.peers[&other].commands, packet.clone());
        }
    }

    pub(in crate::game) fn is_game_master(&self, id: ConnectionId) -> bool {
        self.player(id).is_some_and(|player| {
            self.shared.players.op_level(player.profile.id) >= GAME_MASTER_LEVEL
        })
    }
}
