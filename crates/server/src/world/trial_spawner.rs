use calcite_data::Direction;
use calcite_items::ItemStack;
use calcite_nbt::{Compound, Tag};
use calcite_physics::ClipBlock;

use super::Level;
use super::block_entities::{Data, TrialSpawner, spawned_entity};
use super::blocks::{Pos, UPDATE_ALL, sound_event};
use super::clip::ClipFluid;
use super::interaction::{is_true, value, with};
use super::spawner::{empty_spawn_data, pick_potential, weighted_pick};

const STATE: &str = "trial_spawner_state";
const OMINOUS: &str = "ominous";
const ENTITY: &str = "entity";
const ID: &str = "id";
const FALSE: &str = "false";
const TRUE: &str = "true";
const OPEN_SHUTTER: &str = "minecraft:block.trial_spawner.open_shutter";
const CLOSE_SHUTTER: &str = "minecraft:block.trial_spawner.close_shutter";
const EJECTED_EVENT: i32 = 3014;
const EJECT_ACCURACY: f64 = 2.0;
const EJECT_HEIGHT: f64 = 1.2;
const CENTER: f64 = 0.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrialState {
    Inactive,
    WaitingForPlayers,
    Active,
    WaitingForRewardEjection,
    EjectingReward,
    Cooldown,
}

const STATES: [(TrialState, &str); 6] = [
    (TrialState::Inactive, "inactive"),
    (TrialState::WaitingForPlayers, "waiting_for_players"),
    (TrialState::Active, "active"),
    (
        TrialState::WaitingForRewardEjection,
        "waiting_for_reward_ejection",
    ),
    (TrialState::EjectingReward, "ejecting_reward"),
    (TrialState::Cooldown, "cooldown"),
];

impl TrialState {
    fn of(name: Option<&str>) -> TrialState {
        STATES
            .iter()
            .find(|(_, known)| Some(*known) == name)
            .map_or(TrialState::Inactive, |(state, _)| *state)
    }

    fn name(self) -> &'static str {
        STATES
            .iter()
            .find(|(state, _)| *state == self)
            .map(|(_, name)| *name)
            .expect("every state is named")
    }
}

pub fn has_potentials(potentials: &Tag) -> bool {
    matches!(potentials, Tag::List(entries) if !entries.is_empty())
}

pub fn names_entity(data: &Compound) -> bool {
    data.compound(ENTITY)
        .is_some_and(|entity| entity.string(ID).is_some())
}

impl Level {
    pub fn trial_spawner(&self, pos: Pos) -> Option<&TrialSpawner> {
        match &self.block_entity(pos)?.data {
            Data::TrialSpawner(spawner) => Some(spawner),
            _ => None,
        }
    }

    pub fn trial_spawner_mut(&mut self, pos: Pos) -> Option<&mut TrialSpawner> {
        match &mut self.block_entity_mut(pos)?.data {
            Data::TrialSpawner(spawner) => Some(spawner),
            _ => None,
        }
    }

    pub fn trial_state(&self, pos: Pos) -> (TrialState, bool) {
        let state = self.block(pos);
        (TrialState::of(value(state, STATE)), is_true(state, OMINOUS))
    }

    pub fn set_trial_state(&mut self, pos: Pos, next: TrialState) {
        self.block_entity_changed(pos);
        let state = self.block(pos);
        self.set_block(pos, with(state, STATE, next.name()), UPDATE_ALL);
    }

    pub fn set_trial_ominous(&mut self, pos: Pos) {
        let state = self.block(pos);
        self.set_block(pos, with(state, OMINOUS, TRUE), UPDATE_ALL);
    }

    pub fn clear_trial_ominous(&mut self, pos: Pos) {
        let state = self.block(pos);
        if is_true(state, OMINOUS) {
            self.set_block(pos, with(state, OMINOUS, FALSE), UPDATE_ALL);
        }
    }

    pub fn mark_trial_updated(&mut self, pos: Pos) {
        self.block_entity_changed(pos);
        self.send_block_updated(pos);
    }

    pub fn trial_next_spawn_data(&mut self, pos: Pos, ominous: bool) -> Option<Compound> {
        let spawner = self.trial_spawner(pos)?;
        if let Some(data) = &spawner.spawn_data {
            return Some(data.clone());
        }
        let potentials = spawner.active_config(ominous).spawn_potentials().clone();
        let mut random = self.random.clone();
        let picked = pick_potential(&potentials, &mut random).unwrap_or_else(empty_spawn_data);
        self.random = random;
        self.trial_spawner_mut(pos)?.spawn_data = Some(picked.clone());
        self.mark_trial_updated(pos);
        Some(picked)
    }

    pub fn repick_trial_spawn_data(&mut self, pos: Pos, potentials: &Tag) {
        let mut random = self.random.clone();
        let picked = pick_potential(potentials, &mut random);
        self.random = random;
        let Some(picked) = picked else {
            return;
        };
        if let Some(spawner) = self.trial_spawner_mut(pos) {
            spawner.spawn_data = Some(picked);
            self.mark_trial_updated(pos);
        }
    }

    pub fn pick_trial_loot(&mut self, tables: &[(String, i32)]) -> Option<String> {
        let mut random = self.random.clone();
        let picked = weighted_pick(tables, &mut random);
        self.random = random;
        picked
    }

    pub fn trial_shutter(&mut self, pos: Pos, open: bool) {
        self.play_sound(
            sound_event(if open { OPEN_SHUTTER } else { CLOSE_SHUTTER }),
            pos,
            1.0,
            1.0,
        );
    }

    pub fn eject_trial_reward(&mut self, pos: Pos, drops: Vec<ItemStack>) {
        if drops.is_empty() {
            return;
        }
        let [x, y, z] = pos.map(f64::from);
        for stack in drops {
            self.spawn_item_from(
                [x + CENTER, y + EJECT_HEIGHT, z + CENTER],
                Direction::Up,
                EJECT_ACCURACY,
                stack,
            );
        }
        self.level_event(EJECTED_EVENT, pos, 0);
    }

    pub fn trial_line_of_sight(&self, origin: [f64; 3], dest: [f64; 3]) -> bool {
        let hit = self.clip_with(dest, origin, ClipBlock::Visual, ClipFluid::None);
        hit.miss || hit.pos == origin.map(|axis| axis.floor() as i32)
    }

    pub fn set_trial_spawner_entity(
        &mut self,
        pos: Pos,
        kind: &str,
        data: Option<&Compound>,
    ) -> bool {
        let entity = spawned_entity(kind, data);
        if !self
            .trial_spawner_mut(pos)
            .is_some_and(|spawner| spawner.override_entity(&entity))
        {
            return false;
        }
        self.block_entity_changed(pos);
        let state = self.block(pos);
        self.set_block(
            pos,
            with(state, STATE, TrialState::Inactive.name()),
            UPDATE_ALL,
        );
        self.send_block_updated(pos);
        true
    }
}
