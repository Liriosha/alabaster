use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use calcite_codec::{field, long, map};
use calcite_nbt::{Compound, Tag};

use crate::saved_data::write_saved_data;
use crate::saved_maps::{Parsed, decode_map, identifier_key, map_result};

pub const STOPWATCHES_FILE: &str = "stopwatches";
const MILLIS_PER_SECOND: f64 = 1000.0;

#[derive(Clone, Copy)]
struct Stopwatch {
    creation_time: i64,
    accumulated_elapsed_time: i64,
}

impl Stopwatch {
    fn elapsed_milliseconds(self, now: i64) -> i64 {
        self.accumulated_elapsed_time
            .wrapping_add(now.wrapping_sub(self.creation_time))
    }
}

pub struct Stopwatches {
    stopwatches: BTreeMap<String, Stopwatch>,
    dirty: bool,
}

impl Stopwatches {
    pub fn load(saved: Option<&Compound>, now: i64) -> Parsed<Stopwatches> {
        let fresh = || Stopwatches {
            stopwatches: BTreeMap::new(),
            dirty: true,
        };
        let Some(saved) = saved else {
            return Parsed {
                value: fresh(),
                problem: None,
            };
        };
        let stopwatch = |key: &str, tag: &Tag| {
            let id = identifier_key(key)?;
            let elapsed = long(tag).into_result()?;
            Ok((
                id,
                Stopwatch {
                    creation_time: now,
                    accumulated_elapsed_time: elapsed,
                },
            ))
        };
        let decoded = field(saved, "stopwatches", |tag| {
            map(tag).flat_map(|stopwatches| map_result(decode_map(stopwatches, stopwatch)))
        });
        Parsed::of(
            decoded.map(|stopwatches| Stopwatches {
                stopwatches: stopwatches.into_iter().collect(),
                dirty: false,
            }),
            fresh,
        )
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.stopwatches.keys().map(String::as_str)
    }

    pub fn elapsed_seconds(&self, id: &str, now: i64) -> Option<f64> {
        let stopwatch = self.stopwatches.get(id)?;
        Some(stopwatch.elapsed_milliseconds(now) as f64 / MILLIS_PER_SECOND)
    }

    pub fn add(&mut self, id: &str, now: i64) -> bool {
        if self.stopwatches.contains_key(id) {
            return false;
        }
        self.stopwatches.insert(id.to_owned(), started(now));
        self.dirty = true;
        true
    }

    pub fn restart(&mut self, id: &str, now: i64) -> bool {
        let Some(stopwatch) = self.stopwatches.get_mut(id) else {
            return false;
        };
        *stopwatch = started(now);
        self.dirty = true;
        true
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let removed = self.stopwatches.remove(id).is_some();
        if removed {
            self.dirty = true;
        }
        removed
    }

    pub fn save_if_dirty(&mut self, folder: &Path, now: i64) -> io::Result<()> {
        if !self.dirty && self.stopwatches.is_empty() {
            return Ok(());
        }
        self.dirty = false;
        let mut stopwatches = Compound::new();
        for (id, stopwatch) in &self.stopwatches {
            stopwatches.insert(id.clone(), Tag::Long(stopwatch.elapsed_milliseconds(now)));
        }
        let mut data = Compound::new();
        data.insert("stopwatches".to_owned(), Tag::Compound(stopwatches));
        write_saved_data(folder, STOPWATCHES_FILE, data)
    }
}

fn started(now: i64) -> Stopwatch {
    Stopwatch {
        creation_time: now,
        accumulated_elapsed_time: 0,
    }
}
