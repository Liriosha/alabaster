use calcite_physics::Aabb;

use super::super::Game;
use super::super::commands::Source;
use super::info::InfoId;
use super::places::test_position_around;
use crate::world::blocks::{Pos, UPDATE_LIMIT};

const SPACE_BETWEEN_COLUMNS: i32 = 5;
const SPACE_BETWEEN_ROWS: i32 = 6;

struct DimensionGrid {
    level: usize,
    first: Pos,
    next: Pos,
    row: Aabb,
    count: i32,
    last_batch: Vec<InfoId>,
}

enum Origin {
    AroundSource(Source),
    Fixed(Pos),
}

pub struct Grid {
    per_row: i32,
    clear_on_batch: bool,
    origin: Origin,
    dimensions: Vec<DimensionGrid>,
}

fn unit(pos: Pos) -> Aabb {
    Aabb::new(pos.map(f64::from), pos.map(|value| f64::from(value) + 1.0))
}

fn union(first: &Aabb, second: &Aabb) -> Aabb {
    Aabb::new(
        std::array::from_fn(|axis| first.min[axis].min(second.min[axis])),
        std::array::from_fn(|axis| first.max[axis].max(second.max[axis])),
    )
}

impl Grid {
    pub fn new(source: Source, per_row: i32, clear_on_batch: bool) -> Grid {
        Grid {
            per_row,
            clear_on_batch,
            origin: Origin::AroundSource(source),
            dimensions: Vec::new(),
        }
    }

    pub fn fixed(first: Pos, per_row: i32, clear_on_batch: bool) -> Grid {
        Grid {
            per_row,
            clear_on_batch,
            origin: Origin::Fixed(first),
            dimensions: Vec::new(),
        }
    }
}

impl Game {
    fn grid_mut(&mut self) -> Option<&mut Grid> {
        self.runner().and_then(|runner| runner.grid.as_mut())
    }

    pub(in crate::game) fn grid_batch_start(&mut self) {
        let Some(grid) = self.grid_mut().filter(|grid| grid.clear_on_batch) else {
            return;
        };
        let mut cleared = Vec::new();
        for dimension in &mut grid.dimensions {
            cleared.append(&mut dimension.last_batch);
            dimension.next = dimension.first;
            dimension.row = unit(dimension.first);
            dimension.count = 0;
        }
        for id in cleared {
            let level = self.game_tests.infos[id].level;
            if let Some(test) = self.info_test_box(id) {
                self.clear_space_for_structure(level, &test.test_box());
            }
        }
    }

    pub(in crate::game) fn clear_finished_test(&mut self, id: InfoId) {
        let info = &self.game_tests.infos[id];
        let (level, Some(block)) = (info.level, info.block) else {
            return;
        };
        if let Some(test) = self.info_test_box(id) {
            self.clear_space_for_structure(level, &test.test_box());
        }
        self.shared.world.levels[level].destroy_block(block, false, UPDATE_LIMIT);
        self.send_level_events(level);
    }

    fn grid_dimension(&mut self, level: usize) -> Option<usize> {
        let grid = self.grid_mut()?;
        if let Some(index) = grid
            .dimensions
            .iter()
            .position(|dimension| dimension.level == level)
        {
            return Some(index);
        }
        let first = match &grid.origin {
            Origin::Fixed(first) => *first,
            Origin::AroundSource(source) => {
                let source = source.clone();
                test_position_around(self, &source, level)
            }
        };
        let grid = self.grid_mut()?;
        grid.dimensions.push(DimensionGrid {
            level,
            first,
            next: first,
            row: unit(first),
            count: 0,
            last_batch: Vec::new(),
        });
        Some(grid.dimensions.len() - 1)
    }

    pub(in crate::game) fn grid_spawn(&mut self, id: InfoId) -> Option<InfoId> {
        let level = self.game_tests.infos[id].level;
        let index = self.grid_dimension(level)?;
        let corner = self.grid_mut()?.dimensions[index].next;
        self.game_tests.infos[id].block = Some(corner);
        if !self.prepare_test_structure(id) {
            return None;
        }
        self.game_tests.infos[id].start_execution(1);
        let bounds = self.info_test_box(id)?.test_box().aabb();
        let grid = self.grid_mut()?;
        let per_row = grid.per_row;
        let dimension = &mut grid.dimensions[index];
        dimension.row = union(&dimension.row, &bounds);
        dimension.next[0] += (bounds.max[0] - bounds.min[0]) as i32 + SPACE_BETWEEN_COLUMNS;
        dimension.count += 1;
        if dimension.count >= per_row {
            dimension.count = 0;
            dimension.next[2] +=
                (dimension.row.max[2] - dimension.row.min[2]) as i32 + SPACE_BETWEEN_ROWS;
            dimension.next[0] = dimension.first[0];
            dimension.row = unit(dimension.next);
        }
        dimension.last_batch.push(id);
        Some(id)
    }
}
