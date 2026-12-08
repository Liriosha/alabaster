use calcite_data::{BlockState, Direction};
use std::sync::LazyLock;

use calcite_data::poi_types;
use calcite_world::{HeightmapKind, Occupancy};

use super::Level;
use super::blocks::{Pos, UPDATE_ALL, named};
use super::interaction::{with, within_bounds};
use super::portal::{PORTAL, axis_name, portal_axis};
use super::rectangle::FoundRectangle;

const NETHER_RADIUS: i32 = 16;
const OVERWORLD_RADIUS: i32 = 128;
const SPIRAL_RADIUS: i32 = 16;
const PORTAL_FLAGS: u32 = 18;
const MIN_FALLBACK_Y: i32 = 70;
const FALLBACK_HEADROOM: i32 = 9;
const NETHER_PORTAL: &str = "minecraft:nether_portal";

static NETHER_PORTAL_POI: LazyLock<Option<u16>> = LazyLock::new(|| {
    poi_types()
        .iter()
        .position(|kind| kind.name == NETHER_PORTAL)
        .map(|index| index as u16)
});

fn distance_sqr(first: Pos, second: Pos) -> f64 {
    (0..3)
        .map(|axis| f64::from(first[axis] - second[axis]).powi(2))
        .sum()
}

fn offset(pos: Pos, [dx, dy, dz]: [i32; 3]) -> Pos {
    [pos[0] + dx, pos[1] + dy, pos[2] + dz]
}

fn positive(axis: usize) -> Direction {
    if axis == 0 {
        Direction::East
    } else {
        Direction::South
    }
}

impl Level {
    pub fn find_closest_portal_position(&self, approximate: Pos, to_nether: bool) -> Option<Pos> {
        let radius = if to_nether {
            NETHER_RADIUS
        } else {
            OVERWORLD_RADIUS
        };
        let kind = *NETHER_PORTAL_POI;
        let records = self.poi.borrow_mut().in_square_records(
            &|found| Some(found) == kind,
            approximate,
            radius,
            Occupancy::Any,
        );
        let mut best: Option<Pos> = None;
        for pos in records.into_iter().map(|record| record.pos) {
            if !within_bounds(&self.border, f64::from(pos[0]), f64::from(pos[2]))
                || portal_axis(self.block(pos)).is_none()
            {
                continue;
            }
            let key = |candidate: Pos| (distance_sqr(candidate, approximate), candidate[1]);
            if best.is_none_or(|found| key(pos) < key(found)) {
                best = Some(pos);
            }
        }
        best
    }

    pub fn create_portal(&mut self, origin: Pos, portal_axis: usize) -> Option<FoundRectangle> {
        let direction = positive(portal_axis);
        let max_placeable = self
            .max_y()
            .min(self.min_y() + self.dimension_type.logical_height - 1);
        let mut full: Option<(f64, Pos)> = None;
        let mut partial: Option<(f64, Pos)> = None;
        let step = direction.offset();
        for column in spiral_around(origin, SPIRAL_RADIUS) {
            let height = max_placeable.min(self.motion_blocking_height(column[0], column[2]));
            let ahead = offset(column, step);
            if !self.within_border(column) || !self.within_border(ahead) {
                continue;
            }
            let mut y = height;
            while y >= self.min_y() {
                let mut pos = [column[0], y, column[2]];
                if self.can_portal_replace(pos) {
                    let first_empty = y;
                    while y > self.min_y() && self.can_portal_replace(Direction::Down.relative(pos))
                    {
                        y -= 1;
                        pos = [column[0], y, column[2]];
                    }
                    if y + 4 <= max_placeable {
                        let rise = first_empty - y;
                        if rise <= 0 || rise >= 3 {
                            let base = [column[0], y, column[2]];
                            if self.can_host_frame(base, direction, 0) {
                                let distance = distance_sqr(origin, base);
                                if self.can_host_frame(base, direction, -1)
                                    && self.can_host_frame(base, direction, 1)
                                    && full.is_none_or(|(closest, _)| closest > distance)
                                {
                                    full = Some((distance, base));
                                }
                                if full.is_none()
                                    && partial.is_none_or(|(closest, _)| closest > distance)
                                {
                                    partial = Some((distance, base));
                                }
                            }
                        }
                    }
                }
                y -= 1;
            }
        }
        let corner = match full.or(partial) {
            Some((_, found)) => found,
            None => self.build_fallback_platform(origin, direction, max_placeable)?,
        };
        let obsidian = named("minecraft:obsidian").default_state();
        for width in -1..3 {
            for height in -1..4 {
                if width == -1 || width == 2 || height == -1 || height == 3 {
                    self.set_block(
                        offset(corner, [width * step[0], height, width * step[2]]),
                        obsidian,
                        UPDATE_ALL,
                    );
                }
            }
        }
        let portal = with(PORTAL.default_state(), "axis", axis_name(portal_axis));
        for width in 0..2 {
            for height in 0..3 {
                self.set_block(
                    offset(corner, [width * step[0], height, width * step[2]]),
                    portal,
                    PORTAL_FLAGS,
                );
            }
        }
        Some(FoundRectangle {
            min_corner: corner,
            axis1_size: 2,
            axis2_size: 3,
        })
    }

    fn build_fallback_platform(
        &mut self,
        origin: Pos,
        direction: Direction,
        max_placeable: i32,
    ) -> Option<Pos> {
        let min_start = (self.min_y() + 1).max(MIN_FALLBACK_Y);
        let max_start = max_placeable - FALLBACK_HEADROOM;
        if max_start < min_start {
            return None;
        }
        let step = direction.offset();
        let wanted = [
            f64::from(origin[0] - step[0]),
            f64::from(origin[1].clamp(min_start, max_start)),
            f64::from(origin[2] - step[2]),
        ];
        let clamped = super::interaction::clamp_to_bounds(&self.border, wanted);
        let corner = clamped.map(|value| value.floor() as i32);
        let side = direction.clockwise().offset();
        let obsidian = named("minecraft:obsidian").default_state();
        for across in -1..2 {
            for width in 0..2 {
                for height in -1..3 {
                    let state = if height < 0 {
                        obsidian
                    } else {
                        BlockState::AIR
                    };
                    let at = offset(
                        corner,
                        [
                            width * step[0] + across * side[0],
                            height,
                            width * step[2] + across * side[2],
                        ],
                    );
                    self.set_block(at, state, UPDATE_ALL);
                }
            }
        }
        Some(corner)
    }

    fn within_border(&self, pos: Pos) -> bool {
        within_bounds(&self.border, f64::from(pos[0]), f64::from(pos[2]))
    }

    fn motion_blocking_height(&self, x: i32, z: i32) -> i32 {
        match self.loaded_chunk(x >> 4, z >> 4) {
            Some(chunk) => {
                chunk.height(
                    HeightmapKind::MotionBlocking,
                    (x & 15) as usize,
                    (z & 15) as usize,
                ) + 1
            }
            None => self.min_y(),
        }
    }

    fn can_portal_replace(&self, pos: Pos) -> bool {
        let state = self.block(pos);
        state.block().is_replaceable() && state.fluid_state().is_empty()
    }

    fn can_host_frame(&self, origin: Pos, direction: Direction, across: i32) -> bool {
        let step = direction.offset();
        let side = direction.clockwise().offset();
        for width in -1..3 {
            for height in -1..4 {
                let at = offset(
                    origin,
                    [
                        step[0] * width + side[0] * across,
                        height,
                        step[2] * width + side[2] * across,
                    ],
                );
                if height < 0 && !self.block(at).is_solid() {
                    return false;
                }
                if height >= 0 && !self.can_portal_replace(at) {
                    return false;
                }
            }
        }
        true
    }
}

pub fn spiral_around(center: Pos, radius: i32) -> Vec<Pos> {
    let first = Direction::East.offset();
    let second = Direction::South.offset();
    let directions = [
        first,
        second,
        first.map(|value| -value),
        second.map(|value| -value),
    ];
    let mut last = offset(center, second);
    let legs = 4 * radius;
    let (mut leg, mut leg_size, mut leg_index) = (-1, 0, 0);
    let mut columns = Vec::new();
    loop {
        last = offset(last, directions[((leg + 4) % 4) as usize]);
        if leg_index >= leg_size {
            if leg >= legs {
                return columns;
            }
            leg += 1;
            leg_index = 0;
            leg_size = leg / 2 + 1;
        }
        leg_index += 1;
        columns.push(last);
    }
}
