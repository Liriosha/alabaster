use crate::biome::Biome;

pub const NO_VALUE: f32 = f32::MAX;
pub const CELL_COLUMN_COUNT: usize = 16;
const DENSITY_FACTOR: f32 = 0.1;
const CELLS_PER_SECTION_Y: i32 = 2;
const QUARTS_PER_SECTION: i32 = 4;
pub(super) const INSIDE_MAX: i32 = QUARTS_PER_SECTION - 1;
pub(super) const OUTSIDE_MAX: i32 = QUARTS_PER_SECTION;
const INSIDE_COUNT: i32 = 2 * INSIDE_MAX + 1;

#[derive(Clone, Debug, PartialEq)]
pub struct Packed {
    pub min_section: i32,
    pub max_section: i32,
    pub heights: Option<[f32; CELL_COLUMN_COUNT]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OldArea {
    pub min_y: i32,
    pub height: i32,
}

impl OldArea {
    pub fn of(packed: &Packed) -> OldArea {
        let min_y = packed.min_section << 4;
        OldArea {
            min_y,
            height: (packed.max_section << 4) - min_y,
        }
    }

    pub fn max_y(self) -> i32 {
        self.min_y + self.height - 1
    }

    pub fn min_section(self) -> i32 {
        self.min_y >> 4
    }

    pub fn max_section(self) -> i32 {
        self.max_y() >> 4
    }

    pub fn section_count(self) -> i32 {
        self.max_section() - self.min_section() + 1
    }
}

#[derive(Clone, Debug)]
pub struct BlendingData {
    pub(super) area: OldArea,
    pub(super) heights: [f32; CELL_COLUMN_COUNT],
    pub(super) densities: [Option<Vec<f32>>; CELL_COLUMN_COUNT],
    pub(super) biomes: [Option<Vec<Biome>>; CELL_COLUMN_COUNT],
}

impl BlendingData {
    pub fn unpack(packed: &Packed) -> BlendingData {
        BlendingData {
            area: OldArea::of(packed),
            heights: packed.heights.unwrap_or([NO_VALUE; CELL_COLUMN_COUNT]),
            densities: Default::default(),
            biomes: Default::default(),
        }
    }

    pub fn pack(&self) -> Packed {
        let has_height = self.heights.iter().any(|&height| height != NO_VALUE);
        Packed {
            min_section: self.area.min_section(),
            max_section: self.area.max_section() + 1,
            heights: has_height.then_some(self.heights),
        }
    }

    pub fn area(&self) -> OldArea {
        self.area
    }

    pub(super) fn cell_count_per_column(&self) -> i32 {
        self.area.section_count() * CELLS_PER_SECTION_Y
    }

    pub(super) fn quart_count_per_column(&self) -> i32 {
        self.area.section_count() * QUARTS_PER_SECTION
    }

    fn min_cell_y(&self) -> i32 {
        self.area.min_section() * CELLS_PER_SECTION_Y
    }

    fn column_min_y(&self) -> i32 {
        self.min_cell_y() + 1
    }

    pub(super) fn cell_y_index(&self, cell_y: i32) -> i32 {
        cell_y - self.column_min_y()
    }

    pub fn height(&self, cell_x: i32, _cell_y: i32, cell_z: i32) -> f32 {
        if cell_x == OUTSIDE_MAX || cell_z == OUTSIDE_MAX {
            self.heights[outside_index(cell_x, cell_z)]
        } else if cell_x != 0 && cell_z != 0 {
            NO_VALUE
        } else {
            self.heights[inside_index(cell_x, cell_z)]
        }
    }

    pub fn density(&self, cell_x: i32, cell_y: i32, cell_z: i32) -> f32 {
        if cell_y == self.min_cell_y() {
            DENSITY_FACTOR
        } else if cell_x == OUTSIDE_MAX || cell_z == OUTSIDE_MAX {
            self.column_density(outside_index(cell_x, cell_z), cell_y)
        } else if cell_x != 0 && cell_z != 0 {
            NO_VALUE
        } else {
            self.column_density(inside_index(cell_x, cell_z), cell_y)
        }
    }

    fn column_density(&self, index: usize, cell_y: i32) -> f32 {
        let Some(column) = &self.densities[index] else {
            return NO_VALUE;
        };
        let y_index = self.cell_y_index(cell_y);
        match usize::try_from(y_index).ok().and_then(|y| column.get(y)) {
            Some(&density) => density * DENSITY_FACTOR,
            None => NO_VALUE,
        }
    }

    pub fn each_biome(
        &self,
        [min_cell_x, quart_y, min_cell_z]: [i32; 3],
        visit: &mut dyn FnMut(i32, i32, Biome),
    ) {
        let min_quart = self.area.min_y >> 2;
        if quart_y < min_quart || quart_y > self.area.max_y() >> 2 {
            return;
        }
        let quart_index = (quart_y - min_quart) as usize;
        for (index, column) in self.biomes.iter().enumerate() {
            if let Some(&biome) = column.as_ref().and_then(|column| column.get(quart_index)) {
                visit(
                    min_cell_x + cell_x(index),
                    min_cell_z + cell_z(index),
                    biome,
                );
            }
        }
    }

    pub fn each_height(
        &self,
        [min_cell_x, min_cell_z]: [i32; 2],
        visit: &mut dyn FnMut(i32, i32, f32),
    ) {
        for (index, &height) in self.heights.iter().enumerate() {
            if height != NO_VALUE {
                visit(
                    min_cell_x + cell_x(index),
                    min_cell_z + cell_z(index),
                    height,
                );
            }
        }
    }

    pub fn each_density(
        &self,
        [min_cell_x, min_cell_z]: [i32; 2],
        [from_y, to_y]: [i32; 2],
        visit: &mut dyn FnMut([i32; 3], f32),
    ) {
        let min_cell_y = self.column_min_y();
        let min_index = (from_y - min_cell_y).max(0);
        let max_index = self.cell_count_per_column().min(to_y - min_cell_y);
        for (index, column) in self.densities.iter().enumerate() {
            let Some(column) = column else {
                continue;
            };
            let (x, z) = (min_cell_x + cell_x(index), min_cell_z + cell_z(index));
            for y_index in min_index..max_index {
                visit(
                    [x, y_index + min_cell_y, z],
                    column[y_index as usize] * DENSITY_FACTOR,
                );
            }
        }
    }
}

pub(super) fn inside_index(x: i32, z: i32) -> usize {
    (INSIDE_MAX - x + z) as usize
}

pub(super) fn outside_index(x: i32, z: i32) -> usize {
    (INSIDE_COUNT + x + OUTSIDE_MAX - z) as usize
}

fn cell_x(index: usize) -> i32 {
    let index = index as i32;
    if index < INSIDE_COUNT {
        return zero_if_negative(INSIDE_MAX - index);
    }
    OUTSIDE_MAX - zero_if_negative(OUTSIDE_MAX - (index - INSIDE_COUNT))
}

fn cell_z(index: usize) -> i32 {
    let index = index as i32;
    if index < INSIDE_COUNT {
        return zero_if_negative(index - INSIDE_MAX);
    }
    OUTSIDE_MAX - zero_if_negative((index - INSIDE_COUNT) - OUTSIDE_MAX)
}

fn zero_if_negative(value: i32) -> i32 {
    value & !(value >> 31)
}
