use calcite_protocol::play;

use super::{
    ENTITY_BLOCK_INTERSECTIONS, GAME_EVENT_LISTENERS, GAME_EVENTS, NEIGHBOR_UPDATES,
    REDSTONE_WIRE_ORIENTATIONS, subscription,
};
use crate::game::Game;
use crate::messages::Command;
use crate::world::game_events::{Posted, containing};

impl Game {
    pub(in crate::game) fn debug_game_event(&self, level: usize, posted: &Posted) {
        let game_events = subscription(GAME_EVENTS);
        if self.debug.level_enabled(level, game_events) {
            self.broadcast_debug_event(
                level,
                game_events,
                containing(posted.position),
                &play::debug_game_event(i32::from(posted.event.id()), posted.position),
            );
        }
    }

    pub(super) fn send_neighbor_updates(&mut self, level: usize) {
        let updates = self.shared.world.levels[level].take_neighbor_updates();
        let neighbor_updates = subscription(NEIGHBOR_UPDATES);
        for pos in updates {
            self.broadcast_debug_event(level, neighbor_updates, pos, &play::debug_position(pos));
        }
        let watched = self.debug.level_enabled(level, neighbor_updates);
        self.shared.world.levels[level].watch_neighbor_updates(watched);
    }

    pub(super) fn send_wire_orientations(&mut self, level: usize) {
        let orientations = subscription(REDSTONE_WIRE_ORIENTATIONS);
        for (pos, orientation) in self.shared.world.levels[level].take_wire_orientations() {
            let packet =
                play::debug_block_value(pos, orientations, Some(&play::debug_varint(orientation)));
            self.broadcast_debug_packet(level, orientations, pos, &packet);
        }
        let watched = self.debug.level_enabled(level, orientations);
        self.shared.world.levels[level].watch_wire_orientations(watched);
    }

    pub(super) fn send_new_game_listeners(&mut self, level: usize) {
        let listeners = subscription(GAME_EVENT_LISTENERS);
        for (pos, radius) in self.shared.world.levels[level].take_new_game_listeners() {
            let packet = play::debug_block_value(pos, listeners, Some(&play::debug_varint(radius)));
            self.broadcast_debug_packet(level, listeners, pos, &packet);
        }
        for (id, radius) in self.entities[level].take_announced_listeners() {
            let packet = play::debug_entity_value(id, listeners, Some(&play::debug_varint(radius)));
            for &viewer in self.sights[level].trackers(id) {
                if self.player(viewer).is_some_and(|player| {
                    player
                        .debug_subscriptions(&self.shared)
                        .contains(&listeners)
                }) {
                    let _ = self.peers[&viewer]
                        .commands
                        .send(Command::Send(packet.clone()));
                }
            }
        }
        let watched = self.debug.level_enabled(level, listeners);
        self.shared.world.levels[level].watch_game_listeners(watched);
        self.entities[level].watch_listeners(watched);
    }

    pub(super) fn send_block_intersections(&mut self, level: usize) {
        let intersections = subscription(ENTITY_BLOCK_INTERSECTIONS);
        let world_level = &self.shared.world.levels[level];
        for (pos, kind) in world_level.take_block_intersections() {
            let packet =
                play::debug_block_value(pos, intersections, Some(&play::debug_varint(kind.id())));
            self.broadcast_debug_packet(level, intersections, pos, &packet);
        }
        world_level.watch_block_intersections(self.debug.enabled.contains(&intersections));
    }

    fn broadcast_debug_event(&self, level: usize, subscription: i32, pos: [i32; 3], value: &[u8]) {
        self.broadcast_debug_packet(
            level,
            subscription,
            pos,
            &play::debug_event(subscription, value),
        );
    }

    fn broadcast_debug_packet(
        &self,
        level: usize,
        subscription: i32,
        pos: [i32; 3],
        packet: &[u8],
    ) {
        let chunk = (pos[0] >> 4, pos[2] >> 4);
        for (id, player) in self.in_game() {
            if player.level_index() == level
                && player.tracks_chunk(chunk)
                && player
                    .debug_subscriptions(&self.shared)
                    .contains(&subscription)
            {
                let _ = self.peers[&id]
                    .commands
                    .send(Command::Send(packet.to_vec()));
            }
        }
    }
}
