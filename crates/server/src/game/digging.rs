use super::play::{DigStart, Scores};
use super::{Game, Listener};
use crate::messages::ConnectionId;

impl Game {
    pub(super) fn hit_block_then_dig(&mut self, origin: ConnectionId, dig: &DigStart) {
        self.player_hit_block(origin, dig.pos, dig.state);
        let mut others = Vec::new();
        if let Some(peer) = self.peers.get_mut(&origin)
            && let Listener::Play(player) = &mut peer.listener
        {
            let mut scores = Scores {
                board: &mut self.scoreboard,
                to_others: &mut others,
            };
            player.resume_destroying(dig, &peer.commands, &mut self.shared, &mut scores);
        }
        self.flush_signals(origin);
        self.broadcast_from(origin, &others);
    }
}
