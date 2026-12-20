use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use calcite_codec::{DataResult, Fields, boolean, field, float, long, map, optional_field};
use calcite_java::float_to_string;
use calcite_nbt::{Compound, Tag};

use crate::saved_data::write_saved_data;
use crate::saved_maps::{Parsed, decode_entries, identifier_key, map_entry};

pub const WORLD_CLOCKS_FILE: &str = "world_clocks";
const REGISTRY: &str = "minecraft:world_clock";
const DEFAULT_RATE: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockState {
    pub total_ticks: i64,
    pub partial_tick: f32,
    pub rate: f32,
    pub paused: bool,
}

impl Default for ClockState {
    fn default() -> ClockState {
        ClockState {
            total_ticks: 0,
            partial_tick: 0.0,
            rate: DEFAULT_RATE,
            paused: false,
        }
    }
}

impl ClockState {
    fn tick(&mut self) {
        if self.paused {
            return;
        }
        self.partial_tick += self.rate;
        let full = self.partial_tick.floor();
        self.partial_tick -= full;
        self.total_ticks += full as i64;
    }

    fn decode(tag: &Tag) -> DataResult<'_, ClockState> {
        map(tag).flat_map(|saved| {
            let mut fields = Fields::new();
            let total_ticks = fields.take(field(saved, "total_ticks", long));
            let partial_tick = fields.take(optional_field(saved, "partial_tick", float));
            let rate = fields.take(optional_field(saved, "rate", positive_float));
            let paused = fields.take(optional_field(saved, "paused", boolean));
            fields.finish(|| {
                Some(ClockState {
                    total_ticks: total_ticks?,
                    partial_tick: partial_tick?.unwrap_or(0.0),
                    rate: rate?.unwrap_or(DEFAULT_RATE),
                    paused: paused?.unwrap_or(false),
                })
            })
        })
    }

    fn to_nbt(self) -> Tag {
        let mut out = Compound::new();
        out.insert("total_ticks".to_owned(), Tag::Long(self.total_ticks));
        if self.partial_tick != 0.0 {
            out.insert("partial_tick".to_owned(), Tag::Float(self.partial_tick));
        }
        if self.rate != DEFAULT_RATE {
            out.insert("rate".to_owned(), Tag::Float(self.rate));
        }
        if self.paused {
            out.insert("paused".to_owned(), Tag::Byte(1));
        }
        Tag::Compound(out)
    }
}

fn positive_float(tag: &Tag) -> DataResult<'_, f32> {
    float(tag).flat_map(|value| {
        if value > 0.0 {
            DataResult::Success(value)
        } else {
            DataResult::error(move || format!("Value must be positive: {}", float_to_string(value)))
        }
    })
}

#[derive(Clone, Default)]
pub struct ClockTicks(Arc<[AtomicI64]>);

impl ClockTicks {
    pub fn total_ticks(&self, id: usize) -> Option<i64> {
        self.0.get(id).map(|ticks| ticks.load(Ordering::Relaxed))
    }

    fn publish(&self, states: &[ClockState]) {
        for (ticks, state) in self.0.iter().zip(states) {
            ticks.store(state.total_ticks, Ordering::Relaxed);
        }
    }
}

pub struct Clocks {
    names: &'static [&'static str],
    states: Vec<ClockState>,
    ticks: ClockTicks,
    dirty: bool,
}

impl Clocks {
    pub fn load(saved: Option<&Compound>, names: &'static [&'static str]) -> Parsed<Clocks> {
        let dirty = saved.is_none();
        let empty = Compound::new();
        let saved = saved.unwrap_or(&empty);
        let mut states = vec![ClockState::default(); names.len()];
        let (entries, problem) = decode_entries(saved, |key, tag| {
            let id = identifier_key(key).and_then(|name| {
                names
                    .iter()
                    .position(|known| *known == name)
                    .ok_or_else(|| format!("Failed to get element {name} from registry {REGISTRY}"))
            });
            map_entry(id, ClockState::decode(tag))
        });
        for (id, state) in entries {
            states[id] = state;
        }
        let ticks = ClockTicks(
            states
                .iter()
                .map(|state| AtomicI64::new(state.total_ticks))
                .collect(),
        );
        Parsed {
            value: Clocks {
                names,
                states,
                ticks,
                dirty,
            },
            problem,
        }
    }

    pub fn name(&self, id: usize) -> &'static str {
        self.names[id]
    }

    pub fn id_of(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|known| *known == name)
    }

    pub fn state(&self, id: usize) -> ClockState {
        self.states[id]
    }

    pub fn states(&self) -> &[ClockState] {
        &self.states
    }

    pub fn ticks(&self) -> ClockTicks {
        self.ticks.clone()
    }

    pub fn modify(&mut self, id: usize, change: impl FnOnce(&mut ClockState)) {
        change(&mut self.states[id]);
        self.ticks.publish(&self.states);
        self.dirty = true;
    }

    pub fn tick(&mut self) {
        self.states.iter_mut().for_each(ClockState::tick);
        self.ticks.publish(&self.states);
        self.dirty = true;
    }

    pub fn save_if_dirty(&mut self, folder: &Path) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        self.dirty = false;
        let mut data = Compound::new();
        for (name, state) in self.names.iter().zip(&self.states) {
            data.insert((*name).to_owned(), state.to_nbt());
        }
        write_saved_data(folder, WORLD_CLOCKS_FILE, data)
    }
}
