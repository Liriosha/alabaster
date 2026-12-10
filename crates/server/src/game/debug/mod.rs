mod brains;
mod chunk_values;
mod entity_values;
mod events;
mod pois;
mod tick_time;

use crate::outbox::Outbox;
use calcite_protocol::play;

use super::Game;
use super::entities::mob;
use crate::messages::{Command, ConnectionId};
use crate::world::Level;
use chunk_values::{BlockKey, BlockValues, ChunkKey, ChunkValues, Tracker};
use entity_values::EntityValues;
use pois::PoiValues;

const SUBSCRIPTIONS: &str = "minecraft:debug_subscription";
const RAIDS: &str = "minecraft:raids";
const STRUCTURES: &str = "minecraft:structures";
const BEE_HIVES: &str = "minecraft:bee_hives";
const POIS: &str = "minecraft:pois";
const GOAL_SELECTORS: &str = "minecraft:goal_selectors";
const BEES: &str = "minecraft:bees";
const BREEZES: &str = "minecraft:breezes";
const BRAINS: &str = "minecraft:brains";
const ENTITY_PATHS: &str = "minecraft:entity_paths";
const GAME_EVENTS: &str = "minecraft:game_events";
const ENTITY_BLOCK_INTERSECTIONS: &str = "minecraft:entity_block_intersections";
const GAME_EVENT_LISTENERS: &str = "minecraft:game_event_listeners";
const NEIGHBOR_UPDATES: &str = "minecraft:neighbor_updates";
const REDSTONE_WIRE_ORIENTATIONS: &str = "minecraft:redstone_wire_orientations";
const VILLAGE_SECTIONS: &str = "minecraft:village_sections";
const TICK_TIME: &str = "minecraft:dedicated_server_tick_time";

struct LevelValues {
    sleeping: bool,
    enabled: Vec<i32>,
    structures: ChunkValues,
    raids: ChunkValues,
    hives: BlockValues,
    pois: PoiValues,
    entities: Vec<EntityValues>,
}

impl LevelValues {
    fn register(&mut self, chunk: (i32, i32), has_starts: bool) {
        if has_starts {
            self.structures.register(ChunkKey(chunk));
        }
        self.raids.register(ChunkKey(chunk));
    }

    fn clear(&mut self) {
        self.structures.clear();
        self.raids.clear();
        self.hives.clear();
        for values in &mut self.entities {
            values.clear();
        }
    }

    fn drop_chunk(&mut self, chunk: (i32, i32)) {
        self.structures.drop_chunk(chunk);
        self.raids.drop_chunk(chunk);
        self.hives.drop_chunk(chunk);
    }

    fn send_initial(&self, level: &Level, uuid: u128, chunk: (i32, i32), commands: &Outbox) {
        self.structures.send_initial(uuid, chunk, commands);
        self.raids.send_initial(uuid, chunk, commands);
        self.hives.send_initial(uuid, chunk, commands);
        self.pois.send_initial(level, uuid, chunk, commands);
    }

    fn follow<I: IntoIterator<Item = (i32, i32)>>(
        &mut self,
        level: &Level,
        viewer: (ConnectionId, u128),
        wanted: &[i32],
        tracked: impl FnOnce() -> I,
        commands: &Outbox,
    ) {
        let (id, uuid) = viewer;
        let fresh = [
            self.structures.subscribers.follow(uuid, wanted),
            self.raids.subscribers.follow(uuid, wanted),
            self.hives.subscribers.follow(uuid, wanted),
            self.pois.pois.follow(uuid, wanted),
            self.pois.sections.follow(uuid, wanted),
        ];
        for values in &mut self.entities {
            if values.subscribers.follow(uuid, wanted) {
                values.send_initial(id, uuid, commands);
            }
        }
        if !fresh.contains(&true) {
            return;
        }
        for chunk in tracked() {
            if fresh[0] {
                self.structures.send_initial(uuid, chunk, commands);
            }
            if fresh[1] {
                self.raids.send_initial(uuid, chunk, commands);
            }
            if fresh[2] {
                self.hives.send_initial(uuid, chunk, commands);
            }
            self.pois
                .send_chunk(level, chunk, commands, fresh[3], fresh[4]);
        }
    }

    fn keep_present(&mut self, present: &[u128]) {
        self.structures.subscribers.keep_present(present);
        self.raids.subscribers.keep_present(present);
        self.hives.subscribers.keep_present(present);
        self.pois.keep_present(present);
        for values in &mut self.entities {
            values.subscribers.keep_present(present);
        }
    }
}

#[derive(Default)]
pub(super) struct Debug {
    enabled: Vec<i32>,
    levels: Vec<LevelValues>,
    pub(super) tick_time: tick_time::TickTimeLogger,
}

fn subscription(name: &str) -> i32 {
    calcite_data::registry(SUBSCRIPTIONS)
        .and_then(|registry| registry.id_of(name))
        .map_or(-1, |id| id as i32)
}

impl Debug {
    fn level_enabled(&self, level: usize, subscription: i32) -> bool {
        self.levels
            .get(level)
            .is_some_and(|values| values.enabled.contains(&subscription))
    }

    fn level(&mut self, level: usize) -> &mut LevelValues {
        while self.levels.len() <= level {
            self.levels.push(LevelValues {
                sleeping: true,
                enabled: Vec::new(),
                structures: ChunkValues::new(subscription(STRUCTURES)),
                raids: ChunkValues::new(subscription(RAIDS)),
                hives: BlockValues::new(subscription(BEE_HIVES)),
                pois: PoiValues::new(subscription(POIS), subscription(VILLAGE_SECTIONS)),
                entities: vec![
                    EntityValues::new(
                        subscription(GOAL_SELECTORS),
                        entity_values::is_mob,
                        entity_values::goals,
                    ),
                    EntityValues::new(subscription(BEES), mob::is_bee, entity_values::bee),
                    EntityValues::new(subscription(BREEZES), mob::is_breeze, entity_values::breeze),
                    EntityValues::new(subscription(BRAINS), brains::has_brain, brains::brain),
                    EntityValues::new(
                        subscription(ENTITY_PATHS),
                        entity_values::is_mob,
                        entity_values::path,
                    )
                    .keyed(entity_values::path_key),
                ],
            });
        }
        &mut self.levels[level]
    }

    pub(super) fn chunks_ready(
        &mut self,
        level: usize,
        chunks: &[(i32, i32)],
        has_starts: &dyn Fn((i32, i32)) -> bool,
    ) {
        let values = self.level(level);
        if values.sleeping {
            return;
        }
        for &chunk in chunks {
            values.register(chunk, has_starts(chunk));
        }
    }

    pub(super) fn chunks_dropped(&mut self, level: usize, chunks: &[(i32, i32)]) {
        let values = self.level(level);
        for &chunk in chunks {
            values.drop_chunk(chunk);
        }
    }

    pub(super) fn chunk_sent(
        &mut self,
        world_level: &Level,
        level: usize,
        uuid: u128,
        chunk: (i32, i32),
        commands: &Outbox,
    ) {
        let values = self.level(level);
        if !values.sleeping {
            values.send_initial(world_level, uuid, chunk, commands);
        }
    }
}

impl Game {
    pub(super) fn tick_debug_subscribers(&mut self) {
        let mut enabled: Vec<i32> = Vec::new();
        for (_, player) in self.in_game() {
            for &subscription in player.debug_subscriptions(&self.shared) {
                if !enabled.contains(&subscription) {
                    enabled.push(subscription);
                }
            }
        }
        let paths = subscription(ENTITY_PATHS);
        for level in &self.shared.world.levels {
            level.captures_paths.set(enabled.contains(&paths));
        }
        self.debug.enabled = enabled;
    }

    pub(super) fn log_full_tick_time(&mut self) {
        let Some(packet) = self.debug.tick_time.full_tick() else {
            return;
        };
        let tick_time = subscription(TICK_TIME);
        for (id, player) in self.in_game() {
            if player
                .debug_subscriptions(&self.shared)
                .contains(&tick_time)
            {
                let _ = self.peers[&id].commands.send(Command::Send(packet.clone()));
            }
        }
    }

    pub(super) fn update_tick_time_logging(&mut self) {
        let tick_time = subscription(TICK_TIME);
        let enabled = self.in_game().any(|(_, player)| {
            player
                .debug_subscriptions(&self.shared)
                .contains(&tick_time)
        });
        self.debug.tick_time.set_enabled(enabled);
    }

    pub(super) fn tick_debug_values(&mut self, level: usize) {
        self.send_neighbor_updates(level);
        self.send_wire_orientations(level);
        self.send_new_game_listeners(level);
        self.send_block_intersections(level);
        let mut debug = std::mem::take(&mut self.debug);
        self.sync_debug_values(&mut debug, level);
        self.debug = debug;
    }

    fn sync_debug_values(&self, debug: &mut Debug, level: usize) {
        let should_sleep = debug.enabled.is_empty();
        let world_level = &self.shared.world.levels[level];
        let enabled = debug.enabled.clone();
        let values = debug.level(level);
        values.enabled = enabled;
        if values.sleeping != should_sleep {
            values.sleeping = should_sleep;
            values.clear();
            if !should_sleep {
                for chunk in self.ready_chunks(level) {
                    values.register(chunk, world_level.has_structure_starts(chunk));
                }
            }
        }
        if should_sleep {
            world_level.watch_pois(false);
            return;
        }
        let players: Vec<_> = self
            .in_game()
            .filter(|(_, player)| player.level_index() == level)
            .collect();
        for (id, player) in &players {
            let (uuid, wanted, commands) = (
                player.uuid(),
                player.debug_subscriptions(&self.shared),
                &self.peers[id].commands,
            );
            values.follow(
                world_level,
                (*id, uuid),
                wanted,
                || player.tracked_chunks(),
                commands,
            );
        }
        let present: Vec<u128> = players.iter().map(|(_, player)| player.uuid()).collect();
        values.keep_present(&present);
        let tracks: Vec<Box<dyn Fn((i32, i32)) -> bool + '_>> = players
            .iter()
            .map(|(_, player)| {
                Box::new(move |chunk| player.tracks_chunk(chunk))
                    as Box<dyn Fn((i32, i32)) -> bool + '_>
            })
            .collect();
        let trackers: Vec<Tracker<'_>> = players
            .iter()
            .zip(&tracks)
            .map(|((id, player), tracks)| Tracker {
                uuid: player.uuid(),
                commands: &self.peers[id].commands,
                tracks: tracks.as_ref(),
            })
            .collect();
        values.structures.poll(&trackers, &|ChunkKey(chunk)| {
            Some(play::debug_structures(
                &world_level.structure_debug_boxes(chunk),
            ))
        });
        values.raids.poll(&trackers, &|ChunkKey(chunk)| {
            Some(play::debug_positions(
                &world_level.raids.centers_in_chunk(chunk),
            ))
        });
        values
            .pois
            .send_events(world_level, &world_level.take_poi_events(), &trackers);
        world_level.watch_pois(values.pois.watched());
        if values.hives.subscribers.has_any() {
            for ChunkKey(chunk) in values.raids.keys() {
                for pos in world_level.hives_in(chunk) {
                    if !values.hives.holds(BlockKey(pos)) {
                        values.hives.register(BlockKey(pos));
                    }
                }
            }
            for key in values.hives.keys() {
                if world_level.hive_at(key.0).is_none() {
                    values.hives.drop_source(key, &trackers);
                }
            }
        }
        values.hives.poll(&trackers, &|BlockKey(pos)| {
            let hive = world_level.hive_at(pos)?;
            Some(play::debug_hive(
                i32::from(hive.block),
                hive.occupants as i32,
                hive.honey,
                hive.sedated,
            ))
        });
        for entity_values in &mut values.entities {
            self.sync_entity_values(entity_values, level);
        }
    }

    fn ready_chunks(&self, level: usize) -> Vec<(i32, i32)> {
        let map = &self.shared.world.levels[level].chunk_map;
        map.full_level_chunks()
            .into_iter()
            .filter(|&chunk| map.is_ticking(chunk))
            .collect()
    }
}
