use calcite_nbt::Tag;

use crate::tag::{get, list_of, longs, number_int, set};

pub fn ceil_log2(value: usize) -> usize {
    value.next_power_of_two().trailing_zeros() as usize
}

pub struct PackedBits {
    data: Vec<i64>,
    bits: usize,
    mask: u64,
}

impl PackedBits {
    pub fn new(bits: usize, size: usize) -> PackedBits {
        PackedBits {
            data: vec![0; (size * bits).div_ceil(64)],
            bits,
            mask: (1u64 << bits) - 1,
        }
    }

    pub fn from_raw(bits: usize, size: usize, data: Vec<i64>) -> Option<PackedBits> {
        (data.len() == (size * bits).div_ceil(64)).then_some(PackedBits {
            data,
            bits,
            mask: (1u64 << bits) - 1,
        })
    }

    pub fn bits(&self) -> usize {
        self.bits
    }

    pub fn set(&mut self, index: usize, value: u64) {
        let position = index * self.bits;
        let start = position >> 6;
        let end = ((index + 1) * self.bits - 1) >> 6;
        let shift = position - (start << 6);
        let value = value & self.mask;
        self.data[start] =
            ((self.data[start] as u64 & !(self.mask << shift)) | value << shift) as i64;
        if start != end {
            let shift_bits = 64 - shift;
            let wanted = self.bits - shift_bits;
            self.data[end] =
                ((self.data[end] as u64 >> wanted << wanted) | value >> shift_bits) as i64;
        }
    }

    pub fn get(&self, index: usize) -> usize {
        let position = index * self.bits;
        let start = position >> 6;
        let end = ((index + 1) * self.bits - 1) >> 6;
        let shift = position - (start << 6);
        let low = self.data[start] as u64 >> shift;
        if start == end {
            return (low & self.mask) as usize;
        }
        ((low | (self.data[end] as u64) << (64 - shift)) & self.mask) as usize
    }

    pub fn into_raw(self) -> Vec<i64> {
        self.data
    }
}

pub struct PaletteSection {
    pub palette: Vec<Tag>,
    pub y: i32,
    pub storage: Option<PackedBits>,
}

impl PaletteSection {
    pub fn read(section: &Tag, skippable: impl FnOnce(&mut Vec<Tag>) -> bool) -> PaletteSection {
        let mut palette = list_of(get(section, "Palette"));
        let y = number_int(get(section, "Y"), 0);
        let storage = if skippable(&mut palette) {
            None
        } else {
            let states = get(section, "BlockStates").map(longs).unwrap_or_default();
            PackedBits::from_raw(ceil_log2(palette.len()).max(4), 4096, states)
        };
        PaletteSection {
            palette,
            y,
            storage,
        }
    }

    pub fn skippable(&self) -> bool {
        self.storage.is_none()
    }

    pub fn block(&self, pos: usize) -> usize {
        self.storage.as_ref().map_or(0, |storage| storage.get(pos))
    }

    pub fn write(self, section: &mut Tag) {
        if let Some(storage) = self.storage {
            set(section, "BlockStates", Tag::LongArray(storage.into_raw()));
            set(section, "Palette", Tag::List(self.palette));
        }
    }
}
