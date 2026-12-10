use std::cell::RefCell;

use super::Entities;
use super::box_slots::NO_SLOT;
use super::sections::chunk_of_key;
use crate::physics::Aabb;

const SECTION_SHIFT: i32 = 4;
const CELL_SCALE: f64 = 0.25;
const CELL_EDGE: i32 = 3;
const CELLS: usize = 16;
const INDEXED_MEMBERS: usize = 16;
const WORD_BITS: usize = 64;

#[derive(Default)]
pub struct CellIndex {
    words: usize,
    cells: Vec<u64>,
    always: Vec<u64>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Footprint {
    x: [i8; 2],
    z: [i8; 2],
}

impl Footprint {
    pub const NONE: Footprint = Footprint {
        x: [CELL_EDGE as i8 + 1, -1],
        z: [CELL_EDGE as i8 + 1, -1],
    };

    pub fn of(area: &Aabb, section: i64) -> Footprint {
        let (section_x, section_z) = chunk_of_key(section);
        Footprint {
            x: span(area.min[0], area.max[0], section_x),
            z: span(area.min[2], area.max[2], section_z),
        }
    }

    pub fn holds(&self, other: &Footprint) -> bool {
        self.x[0] <= other.x[0]
            && other.x[1] <= self.x[1]
            && self.z[0] <= other.z[0]
            && other.z[1] <= self.z[1]
    }

    fn mask(&self) -> u16 {
        let mut mask = 0;
        for z in self.z[0]..=self.z[1] {
            for x in self.x[0]..=self.x[1] {
                mask |= 1 << (z as i32 * (CELL_EDGE + 1) + x as i32);
            }
        }
        mask
    }
}

fn span(low: f64, high: f64, section: i32) -> [i8; 2] {
    if low.is_nan() || high.is_nan() {
        return [0, CELL_EDGE as i8];
    }
    let origin = f64::from(section << SECTION_SHIFT);
    let cell = |value: f64| (((value - origin) * CELL_SCALE) as i32).clamp(0, CELL_EDGE) as i8;
    [cell(low), cell(high)]
}

impl Entities {
    pub(super) fn each_candidate(
        &self,
        (section, group): (i64, u32),
        (ids, slots): (&[i32], &[u32]),
        index: &RefCell<Option<CellIndex>>,
        area: &Aabb,
        mut see: impl FnMut(usize),
    ) {
        if ids.len() < INDEXED_MEMBERS {
            (0..ids.len()).for_each(see);
            return;
        }
        let mut held = index.borrow_mut();
        let stale = self.reaches.take_stale(group);
        let index = match &mut *held {
            Some(index) if !stale => index,
            held => held.insert(self.build_cells(section, ids, slots)),
        };
        let wanted = Footprint::of(area, section).mask();
        for word in 0..index.words {
            let mut bits = index.always[word];
            for cell in 0..CELLS {
                if wanted & 1 << cell != 0 {
                    bits |= index.cells[cell * index.words + word];
                }
            }
            while bits != 0 {
                see(word * WORD_BITS + bits.trailing_zeros() as usize);
                bits &= bits - 1;
            }
        }
    }

    fn build_cells(&self, section: i64, ids: &[i32], slots: &[u32]) -> CellIndex {
        let words = ids.len().div_ceil(WORD_BITS);
        let mut index = CellIndex {
            words,
            cells: vec![0; CELLS * words],
            always: vec![0; words],
        };
        for (position, (&id, &slot)) in ids.iter().zip(slots).enumerate() {
            let (word, bit) = (position / WORD_BITS, 1 << (position % WORD_BITS));
            if slot == NO_SLOT {
                index.always[word] |= bit;
                continue;
            }
            let footprint = match self.reach_of(id, slot) {
                Some(area) => Footprint::of(&area, section),
                None => self.reaches.footprint(slot),
            };
            self.reaches.set_footprint(slot, footprint);
            let mask = footprint.mask();
            for cell in 0..CELLS {
                if mask & 1 << cell != 0 {
                    index.cells[cell * words + word] |= bit;
                }
            }
        }
        index
    }
}
