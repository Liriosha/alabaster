use crate::container::ceil_log2;

const COLUMNS: usize = 256;
const SECTION_HEIGHT: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeightPacking {
    bits: usize,
}

impl HeightPacking {
    pub fn for_sections(sections: usize) -> HeightPacking {
        HeightPacking {
            bits: usize::from(ceil_log2(sections * SECTION_HEIGHT + 1)),
        }
    }

    pub fn longs(self) -> usize {
        COLUMNS.div_ceil(64 / self.bits)
    }

    pub fn get(self, longs: &[u64], column: usize) -> u64 {
        let per_long = 64 / self.bits;
        longs.get(column / per_long).map_or(0, |long| {
            long >> ((column % per_long) * self.bits) & self.mask()
        })
    }

    pub fn set(self, longs: &mut [u64], column: usize, value: u64) {
        let per_long = 64 / self.bits;
        let shift = (column % per_long) * self.bits;
        if let Some(long) = longs.get_mut(column / per_long) {
            *long = (*long & !(self.mask() << shift)) | ((value & self.mask()) << shift);
        }
    }

    fn mask(self) -> u64 {
        (1 << self.bits) - 1
    }
}
