use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};

use super::Level;
use super::blocks::{Pos, UPDATE_CLIENTS, UPDATE_LIMIT, named};
use super::interaction::{Effect, facing, is_true, with_bool};

const HAS_EYE: &str = "eye";
const FILL_EVENT: i32 = 1503;
const OPEN_EVENT: i32 = 1038;
const SHAPE: [&str; 5] = ["?vvv?", ">???<", ">???<", ">???<", "?^^^?"];
const SIZE: i32 = 5;
const INNER: i32 = 3;

static FRAME: LazyLock<Block> = LazyLock::new(|| named("minecraft:end_portal_frame"));
static PORTAL: LazyLock<BlockState> =
    LazyLock::new(|| named("minecraft:end_portal").default_state());

fn rotate(
    origin: Pos,
    forwards: Direction,
    up: Direction,
    right: i32,
    down: i32,
    ahead: i32,
) -> Pos {
    let [fx, fy, fz] = forwards.offset();
    let [ux, uy, uz] = up.offset();
    let [rx, ry, rz] = [fy * uz - fz * uy, fz * ux - fx * uz, fx * uy - fy * ux];
    [
        origin[0] + ux * -down + rx * right + fx * ahead,
        origin[1] + uy * -down + ry * right + fy * ahead,
        origin[2] + uz * -down + rz * right + fz * ahead,
    ]
}

impl Level {
    pub fn place_eye(&mut self, pos: Pos, effects: &mut Vec<Effect>) -> bool {
        let state = self.block(pos);
        if state.block() != *FRAME || is_true(state, HAS_EYE) {
            return false;
        }
        let filled = with_bool(state, HAS_EYE, true);
        self.push_entities_up(state, filled, pos);
        self.set_block(pos, filled, UPDATE_CLIENTS);
        self.update_neighbour_for_output_signal(pos, *FRAME);
        self.level_event(FILL_EVENT, pos, 0);
        if let Some(front_top_left) = self.find_portal(pos) {
            let corner = [
                front_top_left[0] - INNER,
                front_top_left[1],
                front_top_left[2] - INNER,
            ];
            for x in 0..INNER {
                for z in 0..INNER {
                    let inside = [corner[0] + x, corner[1], corner[2] + z];
                    self.destroy_block(inside, true, UPDATE_LIMIT);
                    self.set_block(inside, *PORTAL, UPDATE_CLIENTS);
                }
            }
            self.queue_effect(Effect::Global {
                kind: OPEN_EVENT,
                pos: [corner[0] + 1, corner[1], corner[2] + 1],
                data: 0,
            });
        }
        self.drain_events(effects);
        true
    }

    fn find_portal(&self, pos: Pos) -> Option<Pos> {
        for z in 0..SIZE {
            for y in 0..SIZE {
                for x in 0..SIZE {
                    let origin = [pos[0] + x, pos[1] + y, pos[2] + z];
                    for forwards in Direction::ALL {
                        for up in Direction::ALL {
                            if up != forwards
                                && up != forwards.opposite()
                                && self.portal_matches(origin, forwards, up)
                            {
                                return Some(origin);
                            }
                        }
                    }
                }
            }
        }
        None
    }

    fn portal_matches(&self, origin: Pos, forwards: Direction, up: Direction) -> bool {
        SHAPE.iter().enumerate().all(|(down, row)| {
            row.chars().enumerate().all(|(right, symbol)| {
                let at = rotate(origin, forwards, up, right as i32, down as i32, 0);
                let expected = match symbol {
                    '^' => Direction::South,
                    '>' => Direction::West,
                    'v' => Direction::North,
                    '<' => Direction::East,
                    _ => return true,
                };
                if !self.has_chunk_at(at) {
                    return false;
                }
                let state = self.block(at);
                state.block() == *FRAME
                    && is_true(state, HAS_EYE)
                    && facing(state) == Some(expected)
            })
        })
    }
}
