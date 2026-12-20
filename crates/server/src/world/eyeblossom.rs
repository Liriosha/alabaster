use std::sync::LazyLock;

use calcite_data::{Block, BlockState, env_ids};
use calcite_random::RandomSource;

use super::Level;
use super::blocks::{Pos, UPDATE_ALL, named, sound_event};
use super::game_events::{BLOCK_CHANGE, Context};
use super::interaction::{Effect, block_center};

const XZ_RANGE: i32 = 3;
const Y_RANGE: i32 = 2;
const SECTION: i32 = 16;

#[derive(Clone, Copy)]
struct Kind {
    open: bool,
    block: &'static LazyLock<Block>,
    potted: &'static LazyLock<Block>,
    long_sound: &'static LazyLock<u32>,
    short_sound: &'static LazyLock<u32>,
    color: i32,
}

static OPEN_BLOCK: LazyLock<Block> = LazyLock::new(|| named("minecraft:open_eyeblossom"));
static CLOSED_BLOCK: LazyLock<Block> = LazyLock::new(|| named("minecraft:closed_eyeblossom"));
static POTTED_OPEN: LazyLock<Block> = LazyLock::new(|| named("minecraft:potted_open_eyeblossom"));
static POTTED_CLOSED: LazyLock<Block> =
    LazyLock::new(|| named("minecraft:potted_closed_eyeblossom"));
static OPEN_LONG: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.eyeblossom.open_long"));
static OPEN_SHORT: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:block.eyeblossom.open"));
static CLOSE_LONG: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.eyeblossom.close_long"));
static CLOSE_SHORT: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.eyeblossom.close"));

const OPEN: Kind = Kind {
    open: true,
    block: &OPEN_BLOCK,
    potted: &POTTED_OPEN,
    long_sound: &OPEN_LONG,
    short_sound: &OPEN_SHORT,
    color: 16_545_810,
};
const CLOSED: Kind = Kind {
    open: false,
    block: &CLOSED_BLOCK,
    potted: &POTTED_CLOSED,
    long_sound: &CLOSE_LONG,
    short_sound: &CLOSE_SHORT,
    color: 6_250_335,
};

pub struct TrailParticle {
    pub position: [f64; 3],
    pub target: [f64; 3],
    pub color: i32,
    pub duration: i32,
}

fn planted(block: Block) -> Option<Kind> {
    [OPEN, CLOSED]
        .into_iter()
        .find(|kind| block == **kind.block)
}

fn potted(block: Block) -> Option<Kind> {
    [OPEN, CLOSED]
        .into_iter()
        .find(|kind| block == **kind.potted)
}

pub(in crate::world) fn is_eyeblossom(block: Block) -> bool {
    planted(block).is_some()
}

fn transformed(kind: Kind) -> Kind {
    if kind.open { CLOSED } else { OPEN }
}

fn section_range(min: i32, max: i32) -> std::ops::RangeInclusive<i32> {
    (min >> 4)..=(max >> 4)
}

impl Level {
    fn should_be_open(&self, kind: Kind, pos: Pos) -> bool {
        self.block_tri_state(env_ids::EYEBLOSSOM_OPEN, pos)
            .to_bool(kind.open)
    }

    fn spawn_transform_particle(&mut self, kind: Kind, pos: Pos) {
        let start = block_center(pos);
        let lifetime = 0.5 + self.random.next_double();
        let velocity = [
            self.random.next_double() - 0.5,
            self.random.next_double() + 1.0,
            self.random.next_double() - 0.5,
        ];
        let target = [0, 1, 2].map(|axis| start[axis] + velocity[axis] * lifetime);
        let duration = (20.0 * lifetime) as i32;
        self.queue_effect(Effect::Trail(TrailParticle {
            position: start,
            target,
            color: kind.color,
            duration,
        }));
    }

    fn matching_in_box(&self, min: Pos, max: Pos, wanted: BlockState) -> Vec<Pos> {
        let mut found = Vec::new();
        let sections_y = section_range(min[1].max(self.min_y()), max[1].min(self.max_y()));
        for section_x in section_range(min[0], max[0]) {
            for section_z in section_range(min[2], max[2]) {
                for section_y in sections_y.clone() {
                    let origin = [section_x, section_y, section_z].map(|section| section * SECTION);
                    let from = [0, 1, 2].map(|axis| origin[axis].max(min[axis]));
                    let to = [0, 1, 2].map(|axis| (origin[axis] + SECTION - 1).min(max[axis]));
                    for y in from[1]..=to[1] {
                        for z in from[2]..=to[2] {
                            found.extend(
                                (from[0]..=to[0])
                                    .map(|x| [x, y, z])
                                    .filter(|&at| self.block(at) == wanted),
                            );
                        }
                    }
                }
            }
        }
        found
    }

    fn try_changing_eyeblossom(&mut self, state: BlockState, pos: Pos, kind: Kind) -> bool {
        if self.should_be_open(kind, pos) == kind.open {
            return false;
        }
        let next = transformed(kind);
        self.set_block(pos, next.block.default_state(), UPDATE_ALL);
        self.block_game_event(BLOCK_CHANGE, pos, Context::of(None, Some(state)));
        self.spawn_transform_particle(next, pos);
        let [x, y, z] = pos;
        let nearby = self.matching_in_box(
            [x - XZ_RANGE, y - Y_RANGE, z - XZ_RANGE],
            [x + XZ_RANGE, y + Y_RANGE, z + XZ_RANGE],
            state,
        );
        for at in nearby {
            let distance_squared: f64 = (0..3)
                .map(|axis| f64::from(at[axis] - pos[axis]).powi(2))
                .sum();
            let distance = distance_squared.sqrt();
            let delay = self
                .random
                .next_int_between_inclusive((distance * 5.0) as i32, (distance * 10.0) as i32);
            self.schedule_tick(at, state.block(), delay);
        }
        true
    }

    pub(in crate::world) fn eyeblossom_random_tick(&mut self, state: BlockState, pos: Pos) {
        let Some(kind) = planted(state.block()) else {
            return;
        };
        if self.try_changing_eyeblossom(state, pos, kind) {
            self.play_sound(**transformed(kind).long_sound, pos, 1.0, 1.0);
        }
    }

    pub(in crate::world) fn eyeblossom_tick(&mut self, state: BlockState, pos: Pos) {
        let Some(kind) = planted(state.block()) else {
            return;
        };
        if self.try_changing_eyeblossom(state, pos, kind) {
            self.play_sound(**transformed(kind).short_sound, pos, 1.0, 1.0);
        }
    }

    pub(in crate::world) fn potted_eyeblossom_random_tick(&mut self, state: BlockState, pos: Pos) {
        let Some(kind) = potted(state.block()) else {
            return;
        };
        if kind.open == self.should_be_open(kind, pos) {
            return;
        }
        let next = transformed(kind);
        self.set_block(pos, next.potted.default_state(), UPDATE_ALL);
        self.spawn_transform_particle(next, pos);
        self.play_sound(**next.long_sound, pos, 1.0, 1.0);
    }
}
