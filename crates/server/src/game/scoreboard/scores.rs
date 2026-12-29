use std::cell::Cell;

use calcite_java::string_hash;

use super::super::component::{Component, HoverEvent};
use super::{NumberFormat, Objective, Packets, Scoreboard};

#[derive(Clone, Debug, PartialEq)]
pub struct Score {
    pub value: i32,
    pub locked: bool,
    pub display: Option<Box<Component>>,
    pub number_format: Option<Box<NumberFormat>>,
}

impl Default for Score {
    fn default() -> Score {
        Score {
            value: 0,
            locked: true,
            display: None,
            number_format: None,
        }
    }
}

#[derive(Clone, Debug)]
struct Orphan {
    serial: u64,
    objective: Objective,
    score: Score,
}

#[derive(Clone, Debug, Default)]
pub struct PlayerScores {
    scores: Vec<(String, u64, Score)>,
    orphans: Vec<Orphan>,
}

impl PlayerScores {
    pub fn get(&self, objective: &str) -> Option<&Score> {
        self.scores
            .iter()
            .find(|(name, _, _)| name == objective)
            .map(|(_, _, score)| score)
    }

    pub fn get_serial(&self, serial: u64) -> Option<&Score> {
        self.scores
            .iter()
            .find(|(_, entry, _)| *entry == serial)
            .map(|(_, _, score)| score)
    }

    pub fn current(&self) -> impl Iterator<Item = (&str, &Score)> {
        self.scores
            .iter()
            .map(|(name, _, score)| (name.as_str(), score))
    }

    pub fn orphans(&self) -> impl Iterator<Item = (&Objective, &Score)> {
        self.orphans
            .iter()
            .map(|orphan| (&orphan.objective, &orphan.score))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Score)> {
        self.current().chain(
            self.orphans()
                .map(|(objective, score)| (objective.name.as_str(), score)),
        )
    }

    pub fn is_empty(&self) -> bool {
        self.scores.is_empty() && self.orphans.is_empty()
    }

    pub fn set(&mut self, objective: &str, serial: u64, score: Score) {
        match self
            .scores
            .iter_mut()
            .find(|(name, entry, _)| *entry == serial && (serial != u64::MAX || name == objective))
        {
            Some((_, _, existing)) => *existing = score,
            None => self.scores.push((objective.to_owned(), serial, score)),
        }
    }

    pub fn remove_serial(&mut self, serial: u64) -> bool {
        match self
            .scores
            .iter()
            .position(|(_, entry, _)| *entry == serial)
        {
            Some(index) => {
                self.scores.remove(index);
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, objective: &str) -> bool {
        let before = self.scores.len();
        self.scores.retain(|(name, _, _)| name != objective);
        self.scores.len() != before
    }

    fn get_or_create(&mut self, objective: &str, serial: u64) -> (&mut Score, bool) {
        let index = self.scores.iter().position(|(name, entry, _)| {
            *entry == serial && (serial != u64::MAX || name == objective)
        });
        let created = index.is_none();
        let index = index.unwrap_or_else(|| {
            self.scores
                .push((objective.to_owned(), serial, Score::default()));
            self.scores.len() - 1
        });
        (&mut self.scores[index].2, created)
    }

    fn orphan_or_create(&mut self, serial: u64, objective: &Objective) -> &mut Score {
        let index = self
            .orphans
            .iter()
            .position(|orphan| orphan.serial == serial);
        let index = index.unwrap_or_else(|| {
            self.orphans.push(Orphan {
                serial,
                objective: objective.clone(),
                score: Score::default(),
            });
            self.orphans.len() - 1
        });
        &mut self.orphans[index].score
    }
}

#[derive(Clone, Debug)]
pub struct HashedName {
    pub text: String,
    pub hash: i32,
    found: Cell<(u64, usize)>,
}

impl PartialEq for HashedName {
    fn eq(&self, other: &HashedName) -> bool {
        self.text == other.text
    }
}

impl HashedName {
    pub fn new(text: String) -> HashedName {
        let hash = string_hash(&text);
        HashedName {
            text,
            hash,
            found: Cell::new((0, 0)),
        }
    }

    pub fn found_at(&self, generation: u64) -> Option<usize> {
        let (found, position) = self.found.get();
        (found == generation).then_some(position)
    }

    pub fn remember(&self, generation: u64, position: usize) {
        self.found.set((generation, position));
    }

    pub fn key(&self) -> Key<'_> {
        Key {
            text: &self.text,
            hash: self.hash,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Key<'a> {
    pub text: &'a str,
    pub hash: i32,
}

impl<'a> Key<'a> {
    pub fn of(text: &'a str) -> Key<'a> {
        Key {
            text,
            hash: string_hash(text),
        }
    }

    pub fn pair(self) -> (&'a str, i32) {
        (self.text, self.hash)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Holder {
    pub name: String,
    pub display: Option<Box<Component>>,
    hash: i32,
}

impl Holder {
    pub fn named(name: &str) -> Holder {
        Holder::new(name.to_owned(), None)
    }

    pub fn new(name: String, display: Option<Component>) -> Holder {
        let hash = string_hash(&name);
        Holder {
            name,
            display: display.map(Box::new),
            hash,
        }
    }

    pub fn hashed(key: Key, display: Option<Component>) -> Holder {
        Holder {
            name: key.text.to_owned(),
            display: display.map(Box::new),
            hash: key.hash,
        }
    }

    pub fn key(&self) -> Key<'_> {
        Key {
            text: &self.name,
            hash: self.hash,
        }
    }

    pub fn feedback_name(&self) -> Component {
        match &self.display {
            Some(display) => {
                let mut name = (**display).clone();
                name.style.hover_event = Some(Box::new(HoverEvent::Text(Component::literal(
                    self.name.clone(),
                ))));
                name
            }
            None => Component::literal(self.name.clone()),
        }
    }
}

#[derive(Debug)]
pub struct ReadOnlyScore;

pub struct ScoreAccess<'a> {
    owner: Key<'a>,
    display: Option<&'a Component>,
    objective: &'a str,
    serial: u64,
    writable: bool,
    requires_sync: bool,
}

impl Scoreboard {
    pub fn access<'a>(
        &mut self,
        holder: &'a Holder,
        objective: &'a str,
        force_writable: bool,
    ) -> ScoreAccess<'a> {
        self.access_keyed(
            holder.key(),
            holder.display.as_deref(),
            objective,
            force_writable,
        )
    }

    pub fn access_keyed<'a>(
        &mut self,
        owner: Key<'a>,
        display: Option<&'a Component>,
        objective: &'a str,
        force_writable: bool,
    ) -> ScoreAccess<'a> {
        let found = self.objective(objective);
        let read_only = found.is_some_and(|objective| objective.criteria.is_read_only());
        let serial = found.map_or(u64::MAX, |objective| objective.serial);
        self.access_known(
            owner,
            display,
            (objective, serial, read_only),
            force_writable,
        )
    }

    pub fn access_known<'a>(
        &mut self,
        owner: Key<'a>,
        display: Option<&'a Component>,
        (objective, serial, read_only): (&'a str, u64, bool),
        force_writable: bool,
    ) -> ScoreAccess<'a> {
        let (_, created) = self.score_entry_keyed(owner, objective, serial);
        ScoreAccess {
            owner,
            display,
            objective,
            serial,
            writable: force_writable || !read_only,
            requires_sync: created,
        }
    }

    pub fn set_orphan(
        &mut self,
        holder: &Holder,
        serial: u64,
        objective: &Objective,
        value: i32,
    ) -> Result<(), ReadOnlyScore> {
        if objective.criteria.is_read_only() {
            return Err(ReadOnlyScore);
        }
        let scores = self
            .players
            .get_or_insert_with(holder.name.clone(), PlayerScores::default);
        let score = scores.orphan_or_create(serial, objective);
        if objective.display_auto_update
            && let Some(display) = &holder.display
        {
            score.display = Some(display.clone());
        }
        score.value = value;
        self.dirty = true;
        Ok(())
    }

    pub fn change_plain_score(
        &mut self,
        owner: Key,
        objective: &str,
        serial: u64,
        change: impl FnOnce(i32) -> i32,
        out: &mut Packets,
    ) -> i32 {
        let (score, created) = self.score_entry_keyed(owner, objective, serial);
        let value = change(score.value);
        let moved = value != score.value;
        score.value = value;
        if moved {
            self.mirror.set(owner.pair(), objective, value);
        }
        if created || moved {
            self.score_changed(owner.text, objective, out);
        }
        value
    }

    fn score_entry_keyed(
        &mut self,
        owner: Key,
        objective: &str,
        serial: u64,
    ) -> (&mut Score, bool) {
        let text = owner.text;
        let (score, created) = self
            .players
            .get_or_insert_hashed(text, owner.hash, || {
                (text.to_owned(), PlayerScores::default())
            })
            .get_or_create(objective, serial);
        if created {
            self.mirror.set(owner.pair(), objective, score.value);
        }
        (score, created)
    }
}

impl ScoreAccess<'_> {
    fn entry<'b>(&self, board: &'b mut Scoreboard) -> (&'b mut Score, bool) {
        board.score_entry_keyed(self.owner, self.objective, self.serial)
    }

    pub fn get(&self, board: &mut Scoreboard) -> i32 {
        self.entry(board).0.value
    }

    pub fn locked(&self, board: &mut Scoreboard) -> bool {
        self.entry(board).0.locked
    }

    pub fn set(
        &mut self,
        board: &mut Scoreboard,
        value: i32,
        out: &mut Packets,
    ) -> Result<(), ReadOnlyScore> {
        if !self.writable {
            return Err(ReadOnlyScore);
        }
        let auto_update = board
            .objective(self.objective)
            .is_some_and(|objective| objective.display_auto_update);
        let (score, _) = self.entry(board);
        let mut changed = self.requires_sync;
        if auto_update
            && let Some(display) = self.display
            && score.display.as_deref() != Some(display)
        {
            score.display = Some(Box::new(display.clone()));
            changed = true;
        }
        if value != score.value {
            score.value = value;
            changed = true;
            board.mirror.set(self.owner.pair(), self.objective, value);
        }
        if changed {
            self.sync(board, out);
        }
        Ok(())
    }

    pub fn add(
        &mut self,
        board: &mut Scoreboard,
        amount: i32,
        out: &mut Packets,
    ) -> Result<i32, ReadOnlyScore> {
        let value = self.get(board).wrapping_add(amount);
        self.set(board, value, out)?;
        Ok(value)
    }

    pub fn set_display(
        &mut self,
        board: &mut Scoreboard,
        display: Option<Component>,
        out: &mut Packets,
    ) {
        let (score, _) = self.entry(board);
        let display = display.map(Box::new);
        if self.requires_sync || display != score.display {
            score.display = display;
            self.sync(board, out);
        }
    }

    pub fn set_number_format(
        &mut self,
        board: &mut Scoreboard,
        format: Option<NumberFormat>,
        out: &mut Packets,
    ) {
        self.entry(board).0.number_format = format.map(Box::new);
        self.sync(board, out);
    }

    pub fn set_locked(&mut self, board: &mut Scoreboard, locked: bool, out: &mut Packets) {
        self.entry(board).0.locked = locked;
        if self.requires_sync {
            self.sync(board, out);
        }
        board.dirty = true;
    }

    fn sync(&mut self, board: &mut Scoreboard, out: &mut Packets) {
        board.score_changed(self.owner.text, self.objective, out);
        self.requires_sync = false;
    }
}
