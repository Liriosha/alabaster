use calcite_protocol::play;

use super::commands::Target;
use super::play::Relatives;
use super::{Game, Listener, send};
use crate::messages::ConnectionId;

impl Game {
    pub(super) fn set_camera(&mut self, id: ConnectionId, target: Option<Target>) {
        self.point_camera(id, target, true);
    }

    pub(super) fn clear_camera(&mut self, id: ConnectionId) {
        self.point_camera(id, None, false);
    }

    fn point_camera(&mut self, id: ConnectionId, target: Option<Target>, moves: bool) {
        let Some(player) = self.player(id) else {
            return;
        };
        let target = target.filter(|target| *target != Target::Player(id));
        if player.camera() == target {
            return;
        }
        let rotation = player.rotation();
        let Some(camera) = self.view(target.unwrap_or(Target::Player(id))) else {
            return;
        };
        let (camera_id, level, position) = (camera.entity_id(), camera.level(), camera.position());
        if let Some(player) = self.player_mut(id) {
            player.point_camera(target);
        }
        if self
            .player(id)
            .is_some_and(|player| player.level_index() != level)
        {
            self.teleport_player_across(id, level, (position, rotation, Relatives::NONE));
        } else {
            let shared = &self.shared;
            if let Some(peer) = self.peers.get_mut(&id)
                && let Listener::Play(player) = &mut peer.listener
            {
                player.teleport_to(shared, &peer.commands, position, rotation);
            }
        }
        self.flush_signals(id);
        if moves {
            self.move_in_chunk_map(id);
        }
        if let Some(peer) = self.peers.get(&id) {
            send(&peer.commands, play::set_camera(camera_id));
        }
    }

    pub(super) fn follow_camera(&mut self, id: ConnectionId) {
        let Some(target) = self.player(id).and_then(|player| player.camera()) else {
            return;
        };
        let followed = self
            .view(target)
            .filter(|camera| camera.is_alive())
            .map(|camera| (camera.position(), camera.rotation()));
        let Some((position, rotation)) = followed else {
            self.set_camera(id, None);
            return;
        };
        if let Some(player) = self.player_mut(id) {
            player.snap_to_camera(position, rotation);
        }
        self.flush_signals(id);
        self.move_in_chunk_map(id);
        if self
            .player(id)
            .is_some_and(|player| player.wants_to_stop_riding())
        {
            self.set_camera(id, None);
        }
    }

    pub(super) fn teleport_spectators_of(
        &mut self,
        camera: Target,
        old_level: usize,
        transition: &crate::game::play::Transition,
        ticket: Option<super::dimensions::PortalTicket>,
    ) {
        let watching = |watcher: &&ConnectionId| {
            self.player(**watcher).is_some_and(|player| {
                player.level_index() == old_level && player.camera() == Some(camera)
            })
        };
        let watchers: Vec<ConnectionId> = self.joined.iter().filter(watching).copied().collect();
        for watcher in watchers {
            self.change_player_dimension(watcher, transition, ticket);
            self.clear_camera(watcher);
        }
    }
}
