use std::io;
use std::path::Path;

use calcite_codec::{DataResult, Fields, field, list, long, map, string};
use calcite_nbt::{Compound, Tag};
use calcite_world::{Parsed, write_saved_data};

pub const SCHEDULED_FILE: &str = "scheduled_events";
const EVENTS: &str = "events";
const TRIGGER_TIME: &str = "trigger_time";
const ID: &str = "id";
const CALLBACK: &str = "callback";
const TYPE: &str = "type";
const FUNCTION: &str = "minecraft:function";
const FUNCTION_TAG: &str = "minecraft:function_tag";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scheduled {
    Function(String),
    Tag(String),
}

impl Scheduled {
    fn to_nbt(&self) -> Compound {
        let (kind, id) = match self {
            Scheduled::Function(id) => (FUNCTION, id),
            Scheduled::Tag(id) => (FUNCTION_TAG, id),
        };
        let mut compound = Compound::new();
        compound.insert(TYPE.to_owned(), Tag::String(kind.to_owned()));
        compound.insert(ID.to_owned(), Tag::String(id.clone()));
        compound
    }

    fn from_nbt(compound: &Compound) -> Result<Scheduled, String> {
        let kind = compound.string(TYPE).ok_or_else(|| {
            format!(
                "No key {TYPE} in MapLike[{}]",
                Tag::Compound(compound.clone())
            )
        })?;
        let id = compound
            .string(ID)
            .and_then(calcite_data::identifier::parse)
            .ok_or_else(|| {
                format!(
                    "No key {ID} in MapLike[{}]",
                    Tag::Compound(compound.clone())
                )
            })?;
        match calcite_data::identifier::parse(kind).as_deref() {
            Some(FUNCTION) => Ok(Scheduled::Function(id)),
            Some(FUNCTION_TAG) => Ok(Scheduled::Tag(id)),
            _ => Err(format!("Unknown registry key in TimerCallbacks: {kind}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Event {
    trigger_time: i64,
    sequence: u64,
    id: String,
    callback: Scheduled,
}

#[derive(Default)]
pub struct TimerQueue {
    queue: Vec<Event>,
    sequence: u64,
    rows: Vec<(String, Vec<Event>)>,
    dirty: bool,
}

impl TimerQueue {
    pub fn load(saved: Option<&Compound>) -> Parsed<TimerQueue> {
        let fresh = || TimerQueue {
            dirty: true,
            ..TimerQueue::default()
        };
        let Some(saved) = saved else {
            return Parsed {
                value: fresh(),
                problem: None,
            };
        };
        let decoded = field(saved, EVENTS, |events| list(events, event)).map(|events| {
            let mut queue = TimerQueue::default();
            for (trigger_time, id, callback) in events {
                queue.schedule(&id, trigger_time, callback);
            }
            queue
        });
        Parsed::of(decoded, fresh)
    }

    pub fn schedule(&mut self, id: &str, trigger_time: i64, callback: Scheduled) {
        let row = self.rows.iter().position(|(known, _)| known == id);
        if row.is_some_and(|row| {
            self.rows[row]
                .1
                .iter()
                .any(|event| event.trigger_time == trigger_time)
        }) {
            return;
        }
        self.sequence += 1;
        let event = Event {
            trigger_time,
            sequence: self.sequence,
            id: id.to_owned(),
            callback,
        };
        match row {
            Some(row) => self.rows[row].1.push(event.clone()),
            None => self.rows.push((id.to_owned(), vec![event.clone()])),
        }
        let at = self.queue.partition_point(|queued| {
            (queued.trigger_time, queued.sequence) < (event.trigger_time, event.sequence)
        });
        self.queue.insert(at, event);
        self.dirty = true;
    }

    pub fn remove(&mut self, id: &str) -> i32 {
        self.dirty = true;
        let Some(row) = self.rows.iter().position(|(known, _)| known == id) else {
            return 0;
        };
        let (_, events) = self.rows.remove(row);
        for event in &events {
            if let Some(at) = self.queue.iter().position(|queued| queued == event) {
                self.queue.remove(at);
            }
        }
        events.len() as i32
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.rows.iter().map(|(id, _)| id.as_str())
    }

    pub fn pop_due(&mut self, now: i64) -> Option<Scheduled> {
        let first = self.queue.first()?;
        if first.trigger_time > now {
            return None;
        }
        let event = self.queue.remove(0);
        if let Some(row) = self.rows.iter().position(|(known, _)| *known == event.id) {
            let events = &mut self.rows[row].1;
            if let Some(at) = events.iter().position(|known| known.trigger_time == now) {
                events.remove(at);
            }
            if events.is_empty() {
                self.rows.remove(row);
            }
        }
        self.dirty = true;
        Some(event.callback)
    }

    pub fn save_if_dirty(&mut self, folder: &Path) -> io::Result<()> {
        if !std::mem::take(&mut self.dirty) {
            return Ok(());
        }
        let events: Vec<Tag> = self
            .queue
            .iter()
            .map(|event| {
                let mut packed = Compound::new();
                packed.insert(TRIGGER_TIME.to_owned(), Tag::Long(event.trigger_time));
                packed.insert(ID.to_owned(), Tag::String(event.id.clone()));
                packed.insert(CALLBACK.to_owned(), Tag::Compound(event.callback.to_nbt()));
                Tag::Compound(packed)
            })
            .collect();
        let mut data = Compound::new();
        data.insert(EVENTS.to_owned(), Tag::List(events));
        write_saved_data(folder, SCHEDULED_FILE, data)
    }
}

fn event(tag: &Tag) -> DataResult<'_, (i64, String, Scheduled)> {
    map(tag).flat_map(|event| {
        let mut fields = Fields::new();
        let trigger_time = fields.take(field(event, TRIGGER_TIME, long));
        let id = fields.take(field(event, ID, string));
        let callback = fields.take(field(event, CALLBACK, |callback| {
            map(callback).flat_map(|callback| match Scheduled::from_nbt(callback) {
                Ok(scheduled) => DataResult::Success(scheduled),
                Err(message) => DataResult::error(move || message),
            })
        }));
        fields.finish(|| Some((trigger_time?, id?, callback?)))
    })
}
