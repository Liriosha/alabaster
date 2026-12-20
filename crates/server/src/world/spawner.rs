use calcite_nbt::{Compound, Tag};
use calcite_random::RandomSource;

use super::Level;
use super::block_entities::{Data, Spawner, spawn_data};
use super::blocks::Pos;
use super::interaction::block_center;

const UNSET_DELAY: i32 = -1;
pub const DELAY_EVENT: u8 = 1;
const ENTITY: &str = "entity";
const ID: &str = "id";
const DATA: &str = "data";
const WEIGHT: &str = "weight";

#[derive(Default)]
pub struct SpawnerNotes {
    pub data_changed: bool,
    pub delayed: bool,
}

impl Spawner {
    pub fn tick_to_spawn(
        &mut self,
        random: &mut impl RandomSource,
        notes: &mut SpawnerNotes,
    ) -> bool {
        if self.delay == UNSET_DELAY {
            self.delay(random, notes);
        }
        if self.delay > 0 {
            self.delay -= 1;
            return false;
        }
        let next = self.next_spawn_data(random, notes);
        if self.spawn_count <= 0 {
            return false;
        }
        if next
            .compound(ENTITY)
            .is_some_and(|entity| entity.string(ID).is_some())
        {
            return true;
        }
        self.delay(random, notes);
        false
    }

    pub fn delay(&mut self, random: &mut impl RandomSource, notes: &mut SpawnerNotes) {
        let (min, max) = (self.min_spawn_delay, self.max_spawn_delay);
        self.delay = if max <= min {
            min
        } else {
            min + random.next_int_bounded(max - min)
        };
        if let Some(chosen) = self.random_potential(random) {
            self.next_spawn_data = Some(chosen);
            notes.data_changed = true;
        }
        notes.delayed = true;
    }

    pub fn near_player_range(&self) -> f64 {
        f64::from(self.required_player_range)
    }

    fn next_spawn_data(
        &mut self,
        random: &mut impl RandomSource,
        notes: &mut SpawnerNotes,
    ) -> Compound {
        if let Some(data) = &self.next_spawn_data {
            return data.clone();
        }
        let chosen = self
            .random_potential(random)
            .unwrap_or_else(empty_spawn_data);
        self.next_spawn_data = Some(chosen.clone());
        notes.data_changed = true;
        chosen
    }

    fn random_potential(&self, random: &mut impl RandomSource) -> Option<Compound> {
        pick_potential(&self.spawn_potentials, random)
    }
}

pub fn pick_potential(potentials: &Tag, random: &mut impl RandomSource) -> Option<Compound> {
    weighted_pick(&weighted_potentials(potentials), random)
}

pub fn weighted_pick<T: Clone>(entries: &[(T, i32)], random: &mut impl RandomSource) -> Option<T> {
    let total: i32 = entries.iter().map(|(_, weight)| *weight).sum();
    if total == 0 {
        return None;
    }
    let mut selection = random.next_int_bounded(total);
    for (entry, weight) in entries {
        selection -= weight;
        if selection < 0 {
            return Some(entry.clone());
        }
    }
    None
}

impl Level {
    fn spawner_mut(&mut self, pos: Pos) -> Option<&mut Spawner> {
        match &mut self.block_entity_mut(pos)?.data {
            Data::Spawner(spawner) => Some(spawner),
            _ => None,
        }
    }

    pub fn spawner(&self, pos: Pos) -> Option<&Spawner> {
        match &self.block_entity(pos)?.data {
            Data::Spawner(spawner) => Some(spawner),
            _ => None,
        }
    }

    pub(in crate::world) fn tick_spawner(&mut self, pos: Pos) -> Option<Pos> {
        let range = self.spawner(pos)?.near_player_range();
        if !self.spawner_may_tick(block_center(pos), range) {
            return None;
        }
        let mut random = self.random.clone();
        let mut notes = SpawnerNotes::default();
        let spawn = self
            .spawner_mut(pos)?
            .tick_to_spawn(&mut random, &mut notes);
        self.random = random;
        self.spawner_noted(pos, &notes);
        spawn.then_some(pos)
    }

    pub fn spawner_may_tick(&self, center: [f64; 3], range: f64) -> bool {
        self.block_entity_rules.spawner_blocks_work && self.near_alive_player(center, range)
    }

    fn near_alive_player(&self, center: [f64; 3], range: f64) -> bool {
        self.block_entity_rules
            .players
            .iter()
            .filter(|player| player.alive)
            .any(|player| {
                let distance: f64 = (0..3)
                    .map(|axis| (player.position[axis] - center[axis]).powi(2))
                    .sum();
                range < 0.0 || distance < range * range
            })
    }

    pub fn delay_spawner(&mut self, pos: Pos) {
        let mut random = self.random.clone();
        let mut notes = SpawnerNotes::default();
        let Some(spawner) = self.spawner_mut(pos) else {
            return;
        };
        spawner.delay(&mut random, &mut notes);
        self.random = random;
        self.spawner_noted(pos, &notes);
    }

    fn spawner_noted(&mut self, pos: Pos, notes: &SpawnerNotes) {
        if notes.data_changed {
            self.send_block_updated(pos);
        }
        if notes.delayed {
            let block = self.block(pos).block();
            self.block_event(pos, block, DELAY_EVENT, 0);
        }
    }

    pub(in crate::world) fn spawner_triggered(&self, b0: u8) -> bool {
        b0 == DELAY_EVENT
    }
}

pub fn empty_spawn_data() -> Compound {
    let mut data = Compound::new();
    data.insert(ENTITY.to_owned(), Tag::Compound(Compound::new()));
    data
}

fn weighted_potentials(potentials: &Tag) -> Vec<(Compound, i32)> {
    let Tag::List(entries) = potentials else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let Tag::Compound(entry) = entry else {
                return None;
            };
            Some((
                spawn_data(entry.compound(DATA)?)?,
                entry.get(WEIGHT)?.int_value()?,
            ))
        })
        .collect()
}
