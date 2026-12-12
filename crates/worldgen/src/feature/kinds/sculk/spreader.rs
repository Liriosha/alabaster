use std::collections::HashMap;

use calcite_java::{BlockPosKey, OpenHashMap};

use super::cursor::Cursor;
use super::{SculkConfig, SculkLevel};

pub const MAX_CHARGE: i32 = 1000;
pub const MAX_CURSORS: usize = 32;
pub(super) const MAX_CURSOR_DISTANCE: i32 = 1024;
const CHARGE_EVENT: i32 = 3006;
const PARTICLE_SHIFT: i32 = 6;
const PARTICLE_DIVISOR: f32 = 2.3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SculkSpreader {
    pub cursors: Vec<Cursor>,
}

impl SculkSpreader {
    pub fn add_cursors(&mut self, start: [i32; 3], mut charge: i32) {
        while charge > 0 {
            let current = charge.min(MAX_CHARGE);
            self.add_cursor(Cursor::new(start, current));
            charge -= current;
        }
    }

    pub fn add_cursor(&mut self, cursor: Cursor) {
        if self.cursors.len() < MAX_CURSORS {
            self.cursors.push(cursor);
        }
    }

    pub fn update_cursors<L: SculkLevel>(
        &mut self,
        level: &mut L,
        random: &mut L::Random,
        origin: [i32; 3],
        spread_veins: bool,
        config: &SculkConfig,
    ) {
        if self.cursors.is_empty() {
            return;
        }
        let mut processed: Vec<Cursor> = Vec::new();
        let mut mergeable: HashMap<[i32; 3], usize> = HashMap::new();
        let mut charges: OpenHashMap<BlockPosKey, i32> = OpenHashMap::default();
        for mut cursor in std::mem::take(&mut self.cursors) {
            if cursor.is_unreasonable(origin) {
                continue;
            }
            cursor.update(level, random, origin, spread_veins, config);
            if cursor.charge <= 0 {
                level.level_event(CHARGE_EVENT, cursor.position, 0);
                continue;
            }
            let position = cursor.position;
            *charges.get_or_insert_with(BlockPosKey(position), || 0) += cursor.charge;
            match mergeable.get(&position).copied() {
                None => {
                    mergeable.insert(position, processed.len());
                    processed.push(cursor);
                }
                Some(existing)
                    if !config.world_generation
                        && cursor.charge + processed[existing].charge <= MAX_CHARGE =>
                {
                    processed[existing].merge_with(&mut cursor);
                }
                Some(existing) => {
                    let smaller = cursor.charge < processed[existing].charge;
                    processed.push(cursor);
                    if smaller {
                        mergeable.insert(position, processed.len() - 1);
                    }
                }
            }
        }
        for (&BlockPosKey(position), &charge) in charges.iter() {
            let faces = mergeable
                .get(&position)
                .and_then(|&index| processed[index].facings);
            if let Some(faces) = faces
                && charge > 0
            {
                let particles = (calcite_math::log1p(f64::from(charge))
                    / f64::from(PARTICLE_DIVISOR)) as i32
                    + 1;
                level.level_event(
                    CHARGE_EVENT,
                    position,
                    (particles << PARTICLE_SHIFT) + i32::from(faces),
                );
            }
        }
        self.cursors = processed;
    }
}
