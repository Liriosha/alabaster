use std::io;
use std::path::Path;

use calcite_codec::{Fields, int, optional_field};
use calcite_nbt::{Compound, Tag};

use crate::saved_data::write_saved_data;
use crate::saved_maps::Parsed;

pub const WANDERING_TRADER_FILE: &str = "wandering_trader";
const SPAWN_DELAY: &str = "spawn_delay";
const SPAWN_CHANCE: &str = "spawn_chance";
pub const DEFAULT_SPAWN_DELAY: i32 = 24000;
pub const MIN_SPAWN_CHANCE: i32 = 25;

pub struct TraderData {
    spawn_delay: i32,
    spawn_chance: i32,
    dirty: bool,
}

impl TraderData {
    pub fn load(saved: Option<&Compound>) -> Parsed<TraderData> {
        let fresh = || TraderData {
            spawn_delay: DEFAULT_SPAWN_DELAY,
            spawn_chance: MIN_SPAWN_CHANCE,
            dirty: true,
        };
        let Some(saved) = saved else {
            return Parsed {
                value: fresh(),
                problem: None,
            };
        };
        let mut fields = Fields::new();
        let spawn_delay = fields.take(optional_field(saved, SPAWN_DELAY, int));
        let spawn_chance = fields.take(optional_field(saved, SPAWN_CHANCE, int));
        let decoded = fields.finish(|| {
            Some(TraderData {
                spawn_delay: spawn_delay?.unwrap_or(DEFAULT_SPAWN_DELAY),
                spawn_chance: spawn_chance?.unwrap_or(MIN_SPAWN_CHANCE),
                dirty: false,
            })
        });
        Parsed::of(decoded, fresh)
    }

    pub fn spawn_delay(&self) -> i32 {
        self.spawn_delay
    }

    pub fn spawn_chance(&self) -> i32 {
        self.spawn_chance
    }

    pub fn set_spawn_delay(&mut self, delay: i32) {
        if self.spawn_delay != delay {
            self.spawn_delay = delay;
            self.dirty = true;
        }
    }

    pub fn set_spawn_chance(&mut self, chance: i32) {
        if self.spawn_chance != chance {
            self.spawn_chance = chance;
            self.dirty = true;
        }
    }

    pub fn save_if_dirty(&mut self, folder: &Path) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        self.dirty = false;
        let mut data = Compound::new();
        if self.spawn_delay != DEFAULT_SPAWN_DELAY {
            data.insert(SPAWN_DELAY.to_owned(), Tag::Int(self.spawn_delay));
        }
        if self.spawn_chance != MIN_SPAWN_CHANCE {
            data.insert(SPAWN_CHANCE.to_owned(), Tag::Int(self.spawn_chance));
        }
        write_saved_data(folder, WANDERING_TRADER_FILE, data)
    }
}
