mod criteria;
mod format;
mod save;
mod scores;
mod teams;

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasherDefault;
use std::sync::atomic::{AtomicU64, Ordering};

use calcite_data::NameHasher;
use calcite_java::OpenHashMap;
use calcite_protocol::play;

use super::component::{Component, HoverEvent, NAMED_COLORS, encode};

use crate::world::loot_world::ScoreMirror;
pub use criteria::{
    AIR, ARMOR, Criteria, EXPERIENCE, FOOD, HEALTH, LEVEL, RenderType, stat_criteria,
};
pub use format::NumberFormat;
pub use save::{SCOREBOARD_FILE, ScoreboardFile};
use scores::PlayerScores;
pub use scores::{HashedName, Holder, Key, ReadOnlyScore, Score, ScoreAccess};
pub use teams::{
    COLLISION_RULES, CollisionRule, Team, VISIBILITIES, Visibility, teams_allow_damage,
};

const EXPECTED_ENTRIES: usize = 16;
const LOAD_FACTOR: f32 = 0.5;
const FIXED_SLOTS: [&str; 3] = ["list", "sidebar", "below_name"];
const TEAM_SLOT_PREFIX: &str = "sidebar.team.";
pub const SLOT_COUNT: usize = FIXED_SLOTS.len() + NAMED_COLORS.len();

pub type Packets = Vec<Vec<u8>>;

#[derive(Clone, Copy)]
pub enum CriteriaChange {
    Set(i32),
    Add(i32),
}

#[derive(Clone, Debug)]
pub struct Objective {
    pub name: String,
    pub serial: u64,
    pub criteria: Criteria,
    pub display_name: Component,
    pub render_type: RenderType,
    pub display_auto_update: bool,
    pub number_format: Option<NumberFormat>,
}

impl Objective {
    pub fn formatted_display_name(&self) -> Component {
        let mut name = self.display_name.clone();
        name.style.hover_event = Some(Box::new(HoverEvent::Text(Component::literal(
            self.name.clone(),
        ))));
        name.in_square_brackets()
    }

    fn display(&self) -> play::ObjectiveDisplay {
        play::ObjectiveDisplay {
            display_name: encode(&self.display_name),
            render_type: match self.render_type {
                RenderType::Integer => 0,
                RenderType::Hearts => 1,
            },
            number_format: self.number_format.as_ref().map(NumberFormat::wire),
        }
    }
}

pub fn slot_name(slot: usize) -> String {
    match FIXED_SLOTS.get(slot) {
        Some(name) => (*name).to_owned(),
        None => format!(
            "{TEAM_SLOT_PREFIX}{}",
            NAMED_COLORS[slot - FIXED_SLOTS.len()]
        ),
    }
}

pub fn slot_by_name(name: &str) -> Option<usize> {
    (0..SLOT_COUNT).find(|&slot| slot_name(slot) == name)
}

static GENERATIONS: AtomicU64 = AtomicU64::new(1);

fn next_generation() -> u64 {
    GENERATIONS.fetch_add(1, Ordering::Relaxed)
}

pub struct Scoreboard {
    objectives: OpenHashMap<String, Box<Objective>>,
    objective_generation: u64,
    next_serial: u64,
    by_criteria: Vec<(String, Vec<String>)>,
    players: OpenHashMap<String, PlayerScores>,
    display: [Option<String>; SLOT_COUNT],
    tracked: HashSet<String, BuildHasherDefault<NameHasher>>,
    teams: OpenHashMap<String, Team>,
    teams_by_player: HashMap<String, String>,
    mirror: ScoreMirror,
    dirty: bool,
    auto_updating: bool,
}

impl Default for Scoreboard {
    fn default() -> Scoreboard {
        Scoreboard::mirrored(ScoreMirror::default())
    }
}

impl Scoreboard {
    pub fn mirrored(mirror: ScoreMirror) -> Scoreboard {
        Scoreboard {
            objectives: OpenHashMap::with_expected(EXPECTED_ENTRIES, LOAD_FACTOR),
            objective_generation: next_generation(),
            next_serial: 0,
            by_criteria: Vec::new(),
            players: OpenHashMap::with_expected(EXPECTED_ENTRIES, LOAD_FACTOR),
            display: Default::default(),
            tracked: HashSet::default(),
            teams: OpenHashMap::default(),
            teams_by_player: HashMap::new(),
            mirror,
            dirty: false,
            auto_updating: false,
        }
    }
}

impl Scoreboard {
    pub fn objective(&self, name: &str) -> Option<&Objective> {
        self.objectives.get(name).map(Box::as_ref)
    }

    pub fn objective_remembered(&self, name: &HashedName) -> Option<&Objective> {
        if let Some(position) = name.found_at(self.objective_generation) {
            return self.objectives.value_at(position).map(Box::as_ref);
        }
        let position = self.objectives.position_hashed(&name.text, name.hash)?;
        name.remember(self.objective_generation, position);
        self.objectives.value_at(position).map(Box::as_ref)
    }

    pub fn objectives(&self) -> impl Iterator<Item = &Objective> {
        self.objectives.values().map(Box::as_ref)
    }

    pub fn auto_updates_display(&self) -> bool {
        self.auto_updating
    }

    fn note_auto_updates(&mut self) {
        self.auto_updating = self
            .objectives
            .values()
            .any(|objective| objective.display_auto_update);
    }

    pub fn objective_count(&self) -> usize {
        self.objectives.len()
    }

    pub fn add_objective(&mut self, mut objective: Objective) {
        let criteria = objective.criteria.name().to_owned();
        match self
            .by_criteria
            .iter_mut()
            .find(|(name, _)| *name == criteria)
        {
            Some((_, objectives)) => objectives.push(objective.name.clone()),
            None => self
                .by_criteria
                .push((criteria, vec![objective.name.clone()])),
        }
        objective.serial = self.next_serial;
        self.next_serial += 1;
        self.objectives
            .insert(objective.name.clone(), Box::new(objective));
        self.objective_generation = next_generation();
        self.note_auto_updates();
        self.dirty = true;
    }

    pub fn objective_serial(&self, name: &str) -> Option<u64> {
        self.objectives.get(name).map(|objective| objective.serial)
    }

    pub fn modify_objective(
        &mut self,
        name: &str,
        change: impl FnOnce(&mut Objective),
        out: &mut Packets,
    ) {
        let Some(objective) = self.objectives.get_mut(name) else {
            return;
        };
        change(objective);
        if self.tracked.contains(name) {
            out.push(play::change_objective(name, &objective.display()));
        }
        self.note_auto_updates();
        self.dirty = true;
    }

    pub fn remove_objective(&mut self, name: &str, out: &mut Packets) {
        if self.objectives.remove(name).is_none() {
            return;
        }
        self.objective_generation = next_generation();
        self.note_auto_updates();
        for slot in 0..SLOT_COUNT {
            if self.display[slot].as_deref() == Some(name) {
                self.set_display_objective(slot, None, out);
            }
        }
        for (_, objectives) in &mut self.by_criteria {
            objectives.retain(|objective| objective != name);
        }
        for scores in self.players.values_mut() {
            scores.remove(name);
        }
        self.mirror.remove_objective(name);
        if self.tracked.contains(name) {
            self.stop_tracking(name, out);
        }
        self.dirty = true;
    }

    pub fn display_objective(&self, slot: usize) -> Option<&str> {
        self.display[slot].as_deref()
    }

    pub fn set_display_objective(
        &mut self,
        slot: usize,
        objective: Option<String>,
        out: &mut Packets,
    ) {
        let old = std::mem::replace(&mut self.display[slot], objective.clone());
        if let Some(old) = old.filter(|old| Some(old) != objective.as_ref()) {
            if self.display_slot_count(&old) > 0 {
                out.push(play::set_display_objective(
                    slot as i32,
                    objective.as_deref().unwrap_or_default(),
                ));
            } else {
                self.stop_tracking(&old, out);
            }
        }
        if let Some(objective) = objective {
            if self.tracked.contains(&objective) {
                out.push(play::set_display_objective(slot as i32, &objective));
            } else {
                self.start_tracking(&objective, out);
            }
        }
        self.dirty = true;
    }

    pub fn tracked_players(&self) -> impl Iterator<Item = &str> {
        self.players.stream().map(|(name, _)| name.as_str())
    }

    pub fn score(&self, owner: &str, objective: &str) -> Option<&Score> {
        self.players.get(owner)?.get(objective)
    }

    pub fn score_keyed(&self, owner: Key, objective: &Objective) -> Option<&Score> {
        self.players
            .get_hashed(owner.text, owner.hash)?
            .get_serial(objective.serial)
    }

    pub fn player_scores(&self, owner: &str) -> Vec<(&Objective, i32)> {
        let Some(scores) = self.players.get(owner) else {
            return Vec::new();
        };
        let current = scores
            .current()
            .filter_map(|(name, score)| Some((self.objectives.get(name)?.as_ref(), score.value)));
        current
            .chain(
                scores
                    .orphans()
                    .map(|(objective, score)| (objective, score.value)),
            )
            .collect()
    }

    pub fn has_criteria(&self, criteria: &str) -> bool {
        self.by_criteria
            .iter()
            .any(|(name, objectives)| name == criteria && !objectives.is_empty())
    }

    pub fn for_all_objectives(
        &mut self,
        criteria: &str,
        holder: &Holder,
        change: CriteriaChange,
        out: &mut Packets,
    ) {
        let Some((_, objectives)) = self.by_criteria.iter().find(|(name, _)| name == criteria)
        else {
            return;
        };
        for objective in objectives.clone() {
            let mut score = self.access(holder, &objective, true);
            let changed = match change {
                CriteriaChange::Set(value) => score.set(self, value, out),
                CriteriaChange::Add(amount) => score.add(self, amount, out).map(|_| ()),
            };
            changed.expect("forced scores are writable");
        }
    }

    pub fn reset_all(&mut self, owner: &str, out: &mut Packets) {
        if self.players.remove(owner).is_some() {
            self.mirror.reset_all(owner);
            self.player_removed(owner, out);
        }
    }

    pub fn entity_removed(&mut self, uuid: u128, out: &mut Packets) {
        let holder = calcite_java::uuid::uuid_to_string(uuid);
        self.reset_all(&holder, out);
        self.remove_from_team(&holder, out);
    }

    pub fn reset_single(&mut self, owner: Key, objective: &str, serial: u64, out: &mut Packets) {
        let Some(scores) = self.players.get_mut_hashed(owner.text, owner.hash) else {
            return;
        };
        let removed = scores.remove_serial(serial);
        if removed {
            self.mirror.reset(owner.pair(), objective);
        }
        let owner = owner.text;
        if scores.is_empty() {
            if self.players.remove(owner).is_some() {
                self.player_removed(owner, out);
            }
        } else if removed {
            if self.tracked.contains(objective) {
                out.push(play::reset_score(owner, Some(objective)));
            }
            self.dirty = true;
        }
    }

    pub fn join_packets(&self) -> Packets {
        let mut sent: Vec<&str> = Vec::new();
        let mut out: Packets = self.teams().map(Team::add_packet).collect();
        for objective in self.display.iter().flatten() {
            if !sent.contains(&objective.as_str()) {
                out.extend(self.start_tracking_packets(objective));
                sent.push(objective);
            }
        }
        out
    }

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    fn score_changed(&mut self, owner: &str, objective: &str, out: &mut Packets) {
        if self.tracked.contains(objective)
            && let Some(score) = self.score(owner, objective)
        {
            out.push(score_packet(owner, objective, score));
        }
        self.dirty = true;
    }

    fn player_removed(&mut self, owner: &str, out: &mut Packets) {
        if !self.tracked.is_empty() {
            out.push(play::reset_score(owner, None));
        }
        self.dirty = true;
    }

    fn display_slot_count(&self, objective: &str) -> usize {
        self.display
            .iter()
            .filter(|slot| slot.as_deref() == Some(objective))
            .count()
    }

    fn start_tracking_packets(&self, name: &str) -> Packets {
        let Some(objective) = self.objectives.get(name) else {
            return Vec::new();
        };
        let mut out = vec![play::add_objective(name, &objective.display())];
        for slot in 0..SLOT_COUNT {
            if self.display[slot].as_deref() == Some(name) {
                out.push(play::set_display_objective(slot as i32, name));
            }
        }
        for (owner, scores) in self.players.iter() {
            if let Some(score) = scores.get(name) {
                out.push(score_packet(owner, name, score));
            }
        }
        out
    }

    fn start_tracking(&mut self, name: &str, out: &mut Packets) {
        out.extend(self.start_tracking_packets(name));
        self.tracked.insert(name.to_owned());
    }

    fn stop_tracking(&mut self, name: &str, out: &mut Packets) {
        out.push(play::remove_objective(name));
        for slot in 0..SLOT_COUNT {
            if self.display[slot].as_deref() == Some(name) {
                out.push(play::set_display_objective(slot as i32, name));
            }
        }
        self.tracked.remove(name);
    }
}

fn score_packet(owner: &str, objective: &str, score: &Score) -> Vec<u8> {
    let display = score.display.as_deref().map(encode);
    let format = score.number_format.as_deref().map(NumberFormat::wire);
    play::set_score(
        owner,
        objective,
        score.value,
        display.as_ref(),
        format.as_ref(),
    )
}
