use calcite_data::Direction;
use calcite_random::{LegacyRandom, RandomSource};
use calcite_worldgen::HeightmapKind;

use crate::context::Context;
use crate::generate::Stub;
use crate::geometry::BoundingBox;
use crate::kind::PieceKind;
use crate::legacy::LegacyData;
use crate::piece::{
    Piece, PieceData, bounding_box, find_collision, move_below_sea_level, offset_vertically,
};
use crate::random::random_between_inclusive;

const START_Y: i32 = 50;
const MAX_DEPTH: i32 = 8;
const MAX_DISTANCE: i32 = 80;
const SECTION_LENGTH: i32 = 5;
const BELOW_SEA_LEVEL: i32 = 10;

pub enum Shaft {
    Room {
        entrances: Vec<BoundingBox>,
    },
    Corridor {
        has_rails: bool,
        spider_corridor: bool,
        has_placed_spider: bool,
        sections: i32,
    },
    Crossing {
        direction: Direction,
        two_floored: bool,
    },
    Stairs,
}

struct Builder<'r> {
    pieces: Vec<Piece>,
    random: &'r mut LegacyRandom,
    mesa: bool,
}

fn data(mesa: bool, shaft: Shaft) -> PieceData {
    PieceData::Legacy(LegacyData::Mineshaft { mesa, shaft })
}

fn shaft(piece: &Piece) -> &Shaft {
    match &piece.data {
        PieceData::Legacy(LegacyData::Mineshaft { shaft, .. }) => shaft,
        _ => panic!("a mineshaft piece holds mineshaft data"),
    }
}

impl Builder<'_> {
    fn collides(&self, bb: &BoundingBox) -> bool {
        find_collision(&self.pieces, bb).is_some()
    }

    fn corridor_box(&mut self, [x, y, z]: [i32; 3], direction: Direction) -> Option<BoundingBox> {
        let mut length = self.random.next_int_bounded(3) + 2;
        while length > 0 {
            let blocks = length * SECTION_LENGTH;
            let bb = match direction {
                Direction::South => BoundingBox::new(0, 0, 0, 2, 2, blocks - 1),
                Direction::West => BoundingBox::new(-(blocks - 1), 0, 0, 0, 2, 2),
                Direction::East => BoundingBox::new(0, 0, 0, blocks - 1, 2, 2),
                _ => BoundingBox::new(0, 0, -(blocks - 1), 2, 2, 0),
            }
            .moved(x, y, z);
            if !self.collides(&bb) {
                return Some(bb);
            }
            length -= 1;
        }
        None
    }

    fn crossing_box(&mut self, [x, y, z]: [i32; 3], direction: Direction) -> Option<BoundingBox> {
        let top = if self.random.next_int_bounded(4) == 0 {
            6
        } else {
            2
        };
        let bb = match direction {
            Direction::South => BoundingBox::new(-1, 0, 0, 3, top, 4),
            Direction::West => BoundingBox::new(-4, 0, -1, 0, top, 3),
            Direction::East => BoundingBox::new(0, 0, -1, 4, top, 3),
            _ => BoundingBox::new(-1, 0, -4, 3, top, 0),
        }
        .moved(x, y, z);
        (!self.collides(&bb)).then_some(bb)
    }

    fn stairs_box(&self, [x, y, z]: [i32; 3], direction: Direction) -> Option<BoundingBox> {
        let bb = match direction {
            Direction::South => BoundingBox::new(0, -5, 0, 2, 2, 8),
            Direction::West => BoundingBox::new(-8, -5, 0, 0, 2, 2),
            Direction::East => BoundingBox::new(0, -5, 0, 8, 2, 2),
            _ => BoundingBox::new(0, -5, -8, 2, 2, 0),
        }
        .moved(x, y, z);
        (!self.collides(&bb)).then_some(bb)
    }

    fn random_piece(
        &mut self,
        foot: [i32; 3],
        direction: Direction,
        gen_depth: i32,
    ) -> Option<Piece> {
        let selection = self.random.next_int_bounded(100);
        if selection >= 80 {
            let bb = self.crossing_box(foot, direction)?;
            let crossing = Shaft::Crossing {
                direction,
                two_floored: bb.y_span() > 3,
            };
            let mut piece = Piece::new(PieceKind::MineShaftCrossing, gen_depth, bb);
            piece.data = data(self.mesa, crossing);
            Some(piece)
        } else if selection >= 70 {
            let bb = self.stairs_box(foot, direction)?;
            let mut piece = Piece::new(PieceKind::MineShaftStairs, gen_depth, bb);
            piece.orientation = Some(direction);
            piece.data = data(self.mesa, Shaft::Stairs);
            Some(piece)
        } else {
            let bb = self.corridor_box(foot, direction)?;
            let has_rails = self.random.next_int_bounded(3) == 0;
            let spider_corridor = !has_rails && self.random.next_int_bounded(23) == 0;
            let sections = if direction.axis() == 2 {
                bb.z_span()
            } else {
                bb.x_span()
            } / SECTION_LENGTH;
            let corridor = Shaft::Corridor {
                has_rails,
                spider_corridor,
                has_placed_spider: false,
                sections,
            };
            let mut piece = Piece::new(PieceKind::MineShaftCorridor, gen_depth, bb);
            piece.orientation = Some(direction);
            piece.data = data(self.mesa, corridor);
            Some(piece)
        }
    }

    fn generate(&mut self, foot: [i32; 3], direction: Direction, depth: i32) -> Option<usize> {
        if depth > MAX_DEPTH {
            return None;
        }
        let start = self.pieces[0].bb;
        if (foot[0] - start.min_x).abs() > MAX_DISTANCE
            || (foot[2] - start.min_z).abs() > MAX_DISTANCE
        {
            return None;
        }
        let piece = self.random_piece(foot, direction, depth + 1)?;
        self.pieces.push(piece);
        let index = self.pieces.len() - 1;
        self.add_children(index);
        Some(index)
    }

    fn add_children(&mut self, index: usize) {
        match shaft(&self.pieces[index]) {
            Shaft::Room { .. } => self.room_children(index),
            Shaft::Corridor { .. } => self.corridor_children(index),
            Shaft::Crossing {
                direction,
                two_floored,
            } => {
                let (direction, two_floored) = (*direction, *two_floored);
                self.crossing_children(index, direction, two_floored);
            }
            Shaft::Stairs => self.stairs_children(index),
        }
    }

    fn room_children(&mut self, index: usize) {
        let bb = self.pieces[index].bb;
        let depth = self.pieces[index].gen_depth;
        let height_space = (bb.y_span() - 3 - 1).max(1);
        let sides: [(i32, Direction); 4] = [
            (bb.x_span(), Direction::North),
            (bb.x_span(), Direction::South),
            (bb.z_span(), Direction::West),
            (bb.z_span(), Direction::East),
        ];
        for (span, direction) in sides {
            let mut pos = 0;
            while pos < span {
                pos += self.random.next_int_bounded(span);
                if pos + 3 > span {
                    break;
                }
                let y = bb.min_y + self.random.next_int_bounded(height_space) + 1;
                let foot = match direction {
                    Direction::North => [bb.min_x + pos, y, bb.min_z - 1],
                    Direction::South => [bb.min_x + pos, y, bb.max_z + 1],
                    Direction::West => [bb.min_x - 1, y, bb.min_z + pos],
                    _ => [bb.max_x + 1, y, bb.min_z + pos],
                };
                if let Some(child) = self.generate(foot, direction, depth) {
                    let child = self.pieces[child].bb;
                    let entrance = match direction {
                        Direction::North => BoundingBox::new(
                            child.min_x,
                            child.min_y,
                            bb.min_z,
                            child.max_x,
                            child.max_y,
                            bb.min_z + 1,
                        ),
                        Direction::South => BoundingBox::new(
                            child.min_x,
                            child.min_y,
                            bb.max_z - 1,
                            child.max_x,
                            child.max_y,
                            bb.max_z,
                        ),
                        Direction::West => BoundingBox::new(
                            bb.min_x,
                            child.min_y,
                            child.min_z,
                            bb.min_x + 1,
                            child.max_y,
                            child.max_z,
                        ),
                        _ => BoundingBox::new(
                            bb.max_x - 1,
                            child.min_y,
                            child.min_z,
                            bb.max_x,
                            child.max_y,
                            child.max_z,
                        ),
                    };
                    if let PieceData::Legacy(LegacyData::Mineshaft {
                        shaft: Shaft::Room { entrances },
                        ..
                    }) = &mut self.pieces[index].data
                    {
                        entrances.push(entrance);
                    }
                }
                pos += 4;
            }
        }
    }

    fn corridor_children(&mut self, index: usize) {
        let piece = &self.pieces[index];
        let (bb, depth) = (piece.bb, piece.gen_depth);
        let orientation = piece.orientation.expect("corridors are oriented");
        let end = self.random.next_int_bounded(4);
        let y = bb.min_y - 1 + self.random.next_int_bounded(3);
        let (foot, direction) = match orientation {
            Direction::South => match end {
                0 | 1 => ([bb.min_x, y, bb.max_z + 1], orientation),
                2 => ([bb.min_x - 1, y, bb.max_z - 3], Direction::West),
                _ => ([bb.max_x + 1, y, bb.max_z - 3], Direction::East),
            },
            Direction::West => match end {
                0 | 1 => ([bb.min_x - 1, y, bb.min_z], orientation),
                2 => ([bb.min_x, y, bb.min_z - 1], Direction::North),
                _ => ([bb.min_x, y, bb.max_z + 1], Direction::South),
            },
            Direction::East => match end {
                0 | 1 => ([bb.max_x + 1, y, bb.min_z], orientation),
                2 => ([bb.max_x - 3, y, bb.min_z - 1], Direction::North),
                _ => ([bb.max_x - 3, y, bb.max_z + 1], Direction::South),
            },
            _ => match end {
                0 | 1 => ([bb.min_x, y, bb.min_z - 1], orientation),
                2 => ([bb.min_x - 1, y, bb.min_z], Direction::West),
                _ => ([bb.max_x + 1, y, bb.min_z], Direction::East),
            },
        };
        self.generate(foot, direction, depth);
        if depth >= MAX_DEPTH {
            return;
        }
        if orientation != Direction::North && orientation != Direction::South {
            let mut x = bb.min_x + 3;
            while x + 3 <= bb.max_x {
                match self.random.next_int_bounded(5) {
                    0 => {
                        self.generate([x, bb.min_y, bb.min_z - 1], Direction::North, depth + 1);
                    }
                    1 => {
                        self.generate([x, bb.min_y, bb.max_z + 1], Direction::South, depth + 1);
                    }
                    _ => {}
                }
                x += 5;
            }
        } else {
            let mut z = bb.min_z + 3;
            while z + 3 <= bb.max_z {
                match self.random.next_int_bounded(5) {
                    0 => {
                        self.generate([bb.min_x - 1, bb.min_y, z], Direction::West, depth + 1);
                    }
                    1 => {
                        self.generate([bb.max_x + 1, bb.min_y, z], Direction::East, depth + 1);
                    }
                    _ => {}
                }
                z += 5;
            }
        }
    }

    fn crossing_children(&mut self, index: usize, direction: Direction, two_floored: bool) {
        let piece = &self.pieces[index];
        let (bb, depth) = (piece.bb, piece.gen_depth);
        let north = ([bb.min_x + 1, bb.min_y, bb.min_z - 1], Direction::North);
        let south = ([bb.min_x + 1, bb.min_y, bb.max_z + 1], Direction::South);
        let west = ([bb.min_x - 1, bb.min_y, bb.min_z + 1], Direction::West);
        let east = ([bb.max_x + 1, bb.min_y, bb.min_z + 1], Direction::East);
        let exits = match direction {
            Direction::South => [south, west, east],
            Direction::West => [north, south, west],
            Direction::East => [north, south, east],
            _ => [north, west, east],
        };
        for (foot, side) in exits {
            self.generate(foot, side, depth);
        }
        if two_floored {
            let upper = bb.min_y + 3 + 1;
            for (foot, side) in [
                ([bb.min_x + 1, upper, bb.min_z - 1], Direction::North),
                ([bb.min_x - 1, upper, bb.min_z + 1], Direction::West),
                ([bb.max_x + 1, upper, bb.min_z + 1], Direction::East),
                ([bb.min_x + 1, upper, bb.max_z + 1], Direction::South),
            ] {
                if self.random.next_boolean() {
                    self.generate(foot, side, depth);
                }
            }
        }
    }

    fn stairs_children(&mut self, index: usize) {
        let piece = &self.pieces[index];
        let (bb, depth) = (piece.bb, piece.gen_depth);
        let (foot, direction) = match piece.orientation.expect("stairs are oriented") {
            Direction::South => ([bb.min_x, bb.min_y, bb.max_z + 1], Direction::South),
            Direction::West => ([bb.min_x - 1, bb.min_y, bb.min_z], Direction::West),
            Direction::East => ([bb.max_x + 1, bb.min_y, bb.min_z], Direction::East),
            _ => ([bb.min_x, bb.min_y, bb.min_z - 1], Direction::North),
        };
        self.generate(foot, direction, depth);
    }
}

pub fn mineshaft<'g>(ctx: &mut Context, mesa: bool) -> Option<Stub<'g>> {
    ctx.random.next_double();
    let start = [ctx.block_x(8), START_Y, ctx.min_block_z()];
    let [west, north] = [ctx.block_x(2), ctx.block_z(2)];
    let bb = BoundingBox::new(
        west,
        START_Y,
        north,
        west + 7 + ctx.random.next_int_bounded(6),
        54 + ctx.random.next_int_bounded(6),
        north + 7 + ctx.random.next_int_bounded(6),
    );
    let mut room = Piece::new(PieceKind::MineShaftRoom, 0, bb);
    room.data = data(
        mesa,
        Shaft::Room {
            entrances: Vec::new(),
        },
    );
    let mut builder = Builder {
        pieces: vec![room],
        random: &mut ctx.random,
        mesa,
    };
    builder.add_children(0);
    let mut pieces = builder.pieces;
    let sea_level = ctx.dimension.sea_level();
    let dy = if mesa {
        let [x, y, z] = bounding_box(&pieces).center();
        let surface = ctx
            .dimension
            .base_height(x, z, HeightmapKind::WorldSurfaceWg);
        let target = if surface <= sea_level {
            sea_level
        } else {
            random_between_inclusive(&mut ctx.random, sea_level, surface)
        };
        offset_vertically(&mut pieces, target - y);
        target - y
    } else {
        move_below_sea_level(
            &mut pieces,
            sea_level,
            ctx.dimension.generator_min_y(),
            &mut ctx.random,
            BELOW_SEA_LEVEL,
        )
    };
    Some(Stub::built([start[0], start[1] + dy, start[2]], pieces))
}
