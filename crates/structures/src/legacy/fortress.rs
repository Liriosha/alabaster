use calcite_data::Direction;
use calcite_random::{LegacyRandom, RandomSource};

use crate::context::Context;
use crate::generate::Stub;
use crate::geometry::{BoundingBox, random_horizontal};
use crate::kind::PieceKind;
use crate::legacy::{LegacyData, Side, exit};
use crate::piece::{Piece, PieceData, find_collision, move_inside_heights};
use crate::tuning::{Fortress, FortressPiece, PieceWeight, legacy};

const START_OFFSET: i32 = 2;
const START_SIZE: [i32; 3] = [19, 10, 19];

pub struct FortressData {
    pub piece: FortressPiece,
    pub self_seed: i32,
    pub needs_chest: bool,
    pub placed_spawner: bool,
}

struct Weight {
    weight: PieceWeight<FortressPiece>,
    placed: i32,
}

impl Weight {
    fn can_place(&self) -> bool {
        self.weight.max == 0 || self.placed < self.weight.max
    }
}

struct Builder<'r> {
    tuning: &'static Fortress,
    pieces: Vec<Piece>,
    pending: Vec<usize>,
    bridge: Vec<Weight>,
    castle: Vec<Weight>,
    previous: Option<FortressPiece>,
    random: &'r mut LegacyRandom,
}

fn shape(piece: FortressPiece) -> ([i32; 3], [i32; 3], PieceKind) {
    match piece {
        FortressPiece::BridgeStraight => (
            [-1, -3, 0],
            [5, 10, 19],
            PieceKind::NetherFortressBridgeStraight,
        ),
        FortressPiece::BridgeCrossing => (
            [-8, -3, 0],
            [19, 10, 19],
            PieceKind::NetherFortressBridgeCrossing,
        ),
        FortressPiece::RoomCrossing => {
            ([-2, 0, 0], [7, 9, 7], PieceKind::NetherFortressRoomCrossing)
        }
        FortressPiece::StairsRoom => ([-2, 0, 0], [7, 11, 7], PieceKind::NetherFortressStairsRoom),
        FortressPiece::MonsterThrone => (
            [-2, 0, 0],
            [7, 8, 9],
            PieceKind::NetherFortressMonsterThrone,
        ),
        FortressPiece::CastleEntrance => (
            [-5, -3, 0],
            [13, 14, 13],
            PieceKind::NetherFortressCastleEntrance,
        ),
        FortressPiece::SmallCorridor => (
            [-1, 0, 0],
            [5, 7, 5],
            PieceKind::NetherFortressCastleSmallCorridor,
        ),
        FortressPiece::SmallCorridorCrossing => (
            [-1, 0, 0],
            [5, 7, 5],
            PieceKind::NetherFortressCastleSmallCorridorCrossing,
        ),
        FortressPiece::SmallCorridorRightTurn => (
            [-1, 0, 0],
            [5, 7, 5],
            PieceKind::NetherFortressCastleSmallCorridorRightTurn,
        ),
        FortressPiece::SmallCorridorLeftTurn => (
            [-1, 0, 0],
            [5, 7, 5],
            PieceKind::NetherFortressCastleSmallCorridorLeftTurn,
        ),
        FortressPiece::CorridorStairs => (
            [-1, -7, 0],
            [5, 14, 10],
            PieceKind::NetherFortressCastleCorridorStairs,
        ),
        FortressPiece::CorridorTBalcony => (
            [-3, 0, 0],
            [9, 7, 9],
            PieceKind::NetherFortressCastleCorridorTBalcony,
        ),
        FortressPiece::StalkRoom => (
            [-5, -3, 0],
            [13, 14, 13],
            PieceKind::NetherFortressCastleStalkRoom,
        ),
        FortressPiece::BridgeEndFiller => (
            [-1, -3, 0],
            [5, 10, 8],
            PieceKind::NetherFortressBridgeEndFiller,
        ),
    }
}

fn fortress_piece(piece: &Piece) -> FortressPiece {
    match &piece.data {
        PieceData::Legacy(LegacyData::Fortress(data)) => data.piece,
        _ => panic!("a fortress piece holds fortress data"),
    }
}

impl Builder<'_> {
    fn create(
        &mut self,
        piece: FortressPiece,
        foot: [i32; 3],
        direction: Direction,
        gen_depth: i32,
    ) -> Option<Piece> {
        let (offset, size, kind) = shape(piece);
        let bb = BoundingBox::orient_box(foot, offset, size, direction);
        if bb.min_y <= self.tuning.lowest_y || find_collision(&self.pieces, &bb).is_some() {
            return None;
        }
        let mut data = FortressData {
            piece,
            self_seed: 0,
            needs_chest: false,
            placed_spawner: false,
        };
        match piece {
            FortressPiece::BridgeEndFiller => data.self_seed = self.random.next_int(),
            FortressPiece::SmallCorridorLeftTurn | FortressPiece::SmallCorridorRightTurn => {
                data.needs_chest = self.random.next_int_bounded(3) == 0;
            }
            _ => {}
        }
        Some(Piece::oriented(
            kind,
            gen_depth,
            bb,
            direction,
            LegacyData::Fortress(data),
        ))
    }

    fn generate_piece(
        &mut self,
        castle: bool,
        foot: [i32; 3],
        direction: Direction,
        depth: i32,
    ) -> Option<Piece> {
        let weights = if castle { &self.castle } else { &self.bridge };
        let any = weights
            .iter()
            .any(|weight| weight.weight.max > 0 && weight.placed < weight.weight.max);
        let total: i32 = weights.iter().map(|weight| weight.weight.weight).sum();
        let total = if any { total } else { -1 };
        if total > 0 && depth <= self.tuning.max_depth {
            for _ in 0..self.tuning.attempts {
                let mut selection = self.random.next_int_bounded(total);
                let count = if castle {
                    self.castle.len()
                } else {
                    self.bridge.len()
                };
                for index in 0..count {
                    let weights = if castle { &self.castle } else { &self.bridge };
                    let weight = &weights[index];
                    selection -= weight.weight.weight;
                    if selection < 0 {
                        let candidate = weight.weight;
                        if !weight.can_place()
                            || self.previous == Some(candidate.piece) && !candidate.allow_in_row
                        {
                            break;
                        }
                        if let Some(piece) = self.create(candidate.piece, foot, direction, depth) {
                            let weights = if castle {
                                &mut self.castle
                            } else {
                                &mut self.bridge
                            };
                            weights[index].placed += 1;
                            self.previous = Some(candidate.piece);
                            if !weights[index].can_place() {
                                weights.remove(index);
                            }
                            return Some(piece);
                        }
                    }
                }
            }
        }
        self.create(FortressPiece::BridgeEndFiller, foot, direction, depth)
    }

    fn generate_and_add(&mut self, foot: [i32; 3], direction: Direction, depth: i32, castle: bool) {
        let start = self.pieces[0].bb;
        let max = self.tuning.max_distance;
        if (foot[0] - start.min_x).abs() <= max && (foot[2] - start.min_z).abs() <= max {
            if let Some(piece) = self.generate_piece(castle, foot, direction, depth + 1) {
                self.pieces.push(piece);
                self.pending.push(self.pieces.len() - 1);
            }
        } else {
            self.create(FortressPiece::BridgeEndFiller, foot, direction, depth);
        }
    }

    fn child(&mut self, index: usize, side: Side, a: i32, b: i32, castle: bool) {
        let piece = &self.pieces[index];
        let (bb, depth) = (piece.bb, piece.gen_depth);
        if let Some((foot, direction)) = piece
            .orientation
            .and_then(|orientation| exit(&bb, orientation, side, a, b))
        {
            self.generate_and_add(foot, direction, depth, castle);
        }
    }

    fn add_children(&mut self, index: usize) {
        match fortress_piece(&self.pieces[index]) {
            FortressPiece::BridgeCrossing => {
                self.child(index, Side::Forward, 8, 3, false);
                self.child(index, Side::Left, 3, 8, false);
                self.child(index, Side::Right, 3, 8, false);
            }
            FortressPiece::BridgeStraight => self.child(index, Side::Forward, 1, 3, false),
            FortressPiece::CorridorStairs => self.child(index, Side::Forward, 1, 0, true),
            FortressPiece::CorridorTBalcony => {
                let orientation = self.pieces[index].orientation;
                let z_offset = if matches!(orientation, Some(Direction::West | Direction::North)) {
                    5
                } else {
                    1
                };
                let castle = self.random.next_int_bounded(8) > 0;
                self.child(index, Side::Left, 0, z_offset, castle);
                let castle = self.random.next_int_bounded(8) > 0;
                self.child(index, Side::Right, 0, z_offset, castle);
            }
            FortressPiece::CastleEntrance => self.child(index, Side::Forward, 5, 3, true),
            FortressPiece::SmallCorridorCrossing => {
                self.child(index, Side::Forward, 1, 0, true);
                self.child(index, Side::Left, 0, 1, true);
                self.child(index, Side::Right, 0, 1, true);
            }
            FortressPiece::SmallCorridorLeftTurn => self.child(index, Side::Left, 0, 1, true),
            FortressPiece::SmallCorridor => self.child(index, Side::Forward, 1, 0, true),
            FortressPiece::SmallCorridorRightTurn => self.child(index, Side::Right, 0, 1, true),
            FortressPiece::StalkRoom => {
                self.child(index, Side::Forward, 5, 3, true);
                self.child(index, Side::Forward, 5, 11, true);
            }
            FortressPiece::RoomCrossing => {
                self.child(index, Side::Forward, 2, 0, false);
                self.child(index, Side::Left, 0, 2, false);
                self.child(index, Side::Right, 0, 2, false);
            }
            FortressPiece::StairsRoom => self.child(index, Side::Right, 6, 2, false),
            FortressPiece::MonsterThrone | FortressPiece::BridgeEndFiller => {}
        }
    }
}

pub fn fortress<'g>(ctx: &mut Context) -> Option<Stub<'g>> {
    let tuning = &legacy().fortress;
    let position = [ctx.min_block_x(), tuning.start_y, ctx.min_block_z()];
    Some(Stub::new(position, move |ctx| {
        let direction = random_horizontal(&mut ctx.random);
        let foot = [
            ctx.block_x(START_OFFSET),
            tuning.start_y,
            ctx.block_z(START_OFFSET),
        ];
        let bb = BoundingBox::piece_box(foot, direction, START_SIZE);
        let data = FortressData {
            piece: FortressPiece::BridgeCrossing,
            self_seed: 0,
            needs_chest: false,
            placed_spawner: false,
        };
        let start = Piece::oriented(
            PieceKind::NetherFortressBridgeCrossing,
            0,
            bb,
            direction,
            LegacyData::Fortress(data),
        );
        let weights = |list: &[PieceWeight<FortressPiece>]| {
            list.iter()
                .map(|&weight| Weight { weight, placed: 0 })
                .collect()
        };
        let mut builder = Builder {
            tuning,
            pieces: vec![start],
            pending: Vec::new(),
            bridge: weights(&tuning.bridge),
            castle: weights(&tuning.castle),
            previous: None,
            random: &mut ctx.random,
        };
        builder.add_children(0);
        while !builder.pending.is_empty() {
            let pick = builder
                .random
                .next_int_bounded(builder.pending.len() as i32) as usize;
            let index = builder.pending.remove(pick);
            builder.add_children(index);
        }
        let mut pieces = builder.pieces;
        let [lowest, highest] = tuning.heights;
        move_inside_heights(&mut pieces, &mut ctx.random, lowest, highest);
        pieces
    }))
}
