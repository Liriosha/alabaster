use super::Game;
use super::commands::{Target, View};
use super::entities::pickable;
use super::play::Relatives;
use crate::messages::ConnectionId;
use crate::world::interaction::within_border;

const SPECTATE_BUFFER: f64 = 3.0;

impl Game {
    pub(super) fn spectate_entity(&mut self, origin: ConnectionId, entity_id: i32) {
        let Some(player) = self.player(origin).filter(|player| player.is_spectator()) else {
            return;
        };
        let level = player.level_index();
        let eye = player.eye_position(&self.shared, true);
        let target = match self.entities[level].player_connection(entity_id) {
            Some(connection) => Target::Player(connection),
            None => Target::Entity(level, entity_id),
        };
        let Some(view) = self.view(target) else {
            return;
        };
        let border = &self.shared.world.levels[level].border;
        let block = view.position().map(|axis| axis.floor() as i32);
        let reachable = within_border(border, block)
            && player.within_interaction_range(
                &view.bounding_box(&self.shared),
                eye,
                SPECTATE_BUFFER,
            );
        if reachable && spectatable(view) {
            self.set_camera(origin, Some(target));
        }
    }

    pub(super) fn teleport_to_entity(&mut self, origin: ConnectionId, uuid: u128) {
        if !self
            .player(origin)
            .is_some_and(|player| player.is_spectator())
        {
            return;
        }
        let Some(target) = self.target_with_uuid(uuid) else {
            return;
        };
        let Some((level, position, rotation)) = self
            .view(target)
            .map(|view| (view.level(), view.position(), view.rotation()))
        else {
            return;
        };
        self.clear_camera(origin);
        if self
            .player(origin)
            .is_some_and(|player| player.level_index() != level)
        {
            self.teleport_player_across(origin, level, (position, rotation, Relatives::NONE));
            return;
        }
        self.with_player(origin, |player, commands, shared| {
            player.teleport(shared, commands, position, rotation, Relatives::NONE)
        });
    }

    fn target_with_uuid(&self, uuid: u128) -> Option<Target> {
        if let Some(connection) = self.player_by_uuid(uuid) {
            return Some(Target::Player(connection));
        }
        (0..self.entities.len()).find_map(|level| {
            self.entities[level]
                .entity_with_uuid(uuid)
                .map(|id| Target::Entity(level, id))
        })
    }
}

fn spectatable(view: View) -> bool {
    match view {
        View::Player(player) => !player.is_spectator() && !player.is_removed(),
        View::Entity(_, entity) => pickable(entity),
    }
}
