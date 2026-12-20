use calcite_protocol::play::{self, Sound};

use super::{Game, send};
use crate::game::entities::mob::{COPPER_GOLEM, copper_container_user};
use crate::game::sounds::range;
use crate::world::containers::{ContainerSound, ContainerUser};
use crate::world::interaction::SOUND_SOURCE_BLOCKS;

fn distance_squared(from: [f64; 3], to: [f64; 3]) -> f64 {
    from.iter()
        .zip(to)
        .map(|(from, to)| (from - to) * (from - to))
        .sum()
}

impl Game {
    pub(super) fn prepare_container_users(&mut self, level: usize) {
        let world_level = &self.shared.world.levels[level];
        let golems = self.entities[level]
            .of_kinds(|kind| calcite_data::entity_types()[kind].name == COPPER_GOLEM)
            .filter(|entity| !entity.removed)
            .filter_map(|entity| copper_container_user(entity, world_level));
        let users: Vec<ContainerUser> = self
            .in_game()
            .filter(|(_, player)| player.level_index() == level)
            .filter_map(|(_, player)| player.container_user(&self.shared))
            .chain(golems)
            .collect();
        self.shared.world.levels[level].set_container_users(users);
    }

    pub(super) fn send_container_sounds(&mut self, level: usize) {
        let sounds = self.shared.world.levels[level].take_container_sounds();
        for sound in &sounds {
            self.broadcast_container_sound(level, sound);
        }
    }

    fn broadcast_container_sound(&self, level: usize, sound: &ContainerSound) {
        let placed = Sound {
            source: SOUND_SOURCE_BLOCKS,
            position: sound.position,
            volume: sound.volume,
            pitch: sound.pitch,
            seed: sound.seed,
        };
        let packet = play::sound(sound.event as i32, &placed);
        let reach = f64::from(range(sound.volume));
        for (id, player) in self.in_game() {
            if player.level_index() == level
                && distance_squared(sound.position, player.position()) < reach * reach
            {
                send(&self.peers[&id].commands, packet.clone());
            }
        }
    }
}
