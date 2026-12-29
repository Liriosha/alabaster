use std::collections::BTreeSet;
use std::sync::LazyLock;

use calcite_data::Block;
use calcite_java::mth;
use calcite_random::{LegacyRandom, RandomSource, unique_seed};
use calcite_worldgen::feature::{LevelReader, island, place_gateway};

use super::blocks::{Pos, named};
use super::portal_kind::END;
use super::{Level, World};

const EXIT_DISTANCE: f64 = 1024.0;
const NORMALIZE_EPSILON: f32 = 1.0E-5;
const CHUNK_STEP: f64 = 16.0;
const CHUNK_LIMIT: i32 = 16;
const SPAWN_FLOOR: i32 = 30;
const ISLAND_HEIGHT: f64 = 75.0;
const ISLAND_SIZES: i32 = 3;
const ISLAND_MIN_SIZE: f32 = 4.0;
const TALLEST_REACH: i32 = 16;
const GATEWAY_RISE: i32 = 10;

static END_STONE: LazyLock<Block> = LazyLock::new(|| named("minecraft:end_stone"));

type ChunkPos = (i32, i32);

fn chunk_containing(xz: [f64; 2]) -> ChunkPos {
    (
        mth::floor(xz[0] / CHUNK_STEP),
        mth::floor(xz[1] / CHUNK_STEP),
    )
}

fn chunks_around([x, _, z]: Pos, reach: i32) -> Vec<ChunkPos> {
    let (low, high) = (
        [(x - reach) >> 4, (z - reach) >> 4],
        [(x + reach) >> 4, (z + reach) >> 4],
    );
    (low[0]..=high[0])
        .flat_map(|chunk_x| (low[1]..=high[1]).map(move |chunk_z| (chunk_x, chunk_z)))
        .collect()
}

fn island_chunks(origin: Pos, random: &LegacyRandom) -> Vec<ChunkPos> {
    let size = random.clone().next_int_bounded(ISLAND_SIZES) as f32 + ISLAND_MIN_SIZE;
    let reach = size as i32;
    let mut chunks = BTreeSet::new();
    for x in -reach..=reach {
        for z in -reach..=reach {
            if ((x * x + z * z) as f32) <= (size + 1.0) * (size + 1.0) {
                chunks.insert(((origin[0] + x) >> 4, (origin[2] + z) >> 4));
            }
        }
    }
    chunks.into_iter().collect()
}

impl World {
    pub fn search_gateway_exit(&mut self, level: usize, entry: Pos) {
        if self.levels[level].name != END || self.levels[level].gateway_exit(entry).is_some() {
            return;
        }
        let tentative = self.exit_xz_tentative(level, entry);
        let chunk = chunk_containing(tentative);
        self.load_full_now(level, &[chunk]);
        let spawn = match self.levels[level].valid_spawn_in_chunk(chunk) {
            Some(spawn) => spawn,
            None => self.place_exit_island(level, tentative),
        };
        self.load_full_now(level, &chunks_around(spawn, TALLEST_REACH));
        let [x, y, z] = self.levels[level].tallest_block(spawn, TALLEST_REACH, true);
        let exit = [x, y + GATEWAY_RISE, z];
        let level = &mut self.levels[level];
        level.with_own_random(&mut LegacyRandom::new(unique_seed()), |growing, random| {
            place_gateway(growing, random, exit, Some(entry), false)
        });
        let exact = level.gateway_exact(entry);
        level.set_gateway_exit(entry, exit, exact);
    }

    fn exit_xz_tentative(&mut self, level: usize, [x, _, z]: Pos) -> [f64; 2] {
        let (x, z) = (f64::from(x), f64::from(z));
        let length = (x * x + z * z).sqrt();
        let direction = if length < f64::from(NORMALIZE_EPSILON) {
            [0.0, 0.0]
        } else {
            [x / length, z / length]
        };
        let mut position = direction.map(|axis| axis * EXIT_DISTANCE);
        let mut limit = CHUNK_LIMIT;
        while !self.chunk_empty(level, position) && limit > 0 {
            limit -= 1;
            position = [0, 1].map(|axis| position[axis] + direction[axis] * -CHUNK_STEP);
        }
        let mut limit = CHUNK_LIMIT;
        while self.chunk_empty(level, position) && limit > 0 {
            limit -= 1;
            position = [0, 1].map(|axis| position[axis] + direction[axis] * CHUNK_STEP);
        }
        position
    }

    fn chunk_empty(&mut self, level: usize, xz: [f64; 2]) -> bool {
        let chunk = chunk_containing(xz);
        self.load_full_now(level, &[chunk]);
        self.levels[level].highest_filled_section(chunk).is_none()
    }

    fn place_exit_island(&mut self, level: usize, tentative: [f64; 2]) -> Pos {
        let origin = [
            mth::floor(tentative[0] + 0.5),
            mth::floor(ISLAND_HEIGHT),
            mth::floor(tentative[1] + 0.5),
        ];
        let mut random = LegacyRandom::new(calcite_protocol::play::pack_position(origin));
        self.load_full_now(level, &island_chunks(origin, &random));
        self.levels[level].with_own_random(&mut random, |growing, random| {
            island(growing, random, origin)
        });
        origin
    }
}

impl Level {
    fn highest_filled_section(&self, chunk: ChunkPos) -> Option<usize> {
        self.loaded_chunk(chunk.0, chunk.1)?
            .sections
            .iter()
            .rposition(|section| !section.has_only_air())
    }

    fn valid_spawn_in_chunk(&self, chunk: ChunkPos) -> Option<Pos> {
        let loaded = self.loaded_chunk(chunk.0, chunk.1)?;
        let max_y = match self.highest_filled_section(chunk) {
            Some(section) => loaded.min_y + 16 * section as i32,
            None => loaded.min_y,
        } + 15;
        let open = |x: usize, y: i32, z: usize| {
            let pos = [chunk.0 * 16 + x as i32, y, chunk.1 * 16 + z as i32];
            !self.collision_shape_full_block(loaded.block(x, y, z), pos)
        };
        let mut closest: Option<(Pos, f64)> = None;
        for z in 0..16 {
            for y in SPAWN_FLOOR..=max_y {
                for x in 0..16 {
                    if loaded.block(x, y, z).block() != *END_STONE
                        || !open(x, y + 1, z)
                        || !open(x, y + 2, z)
                    {
                        continue;
                    }
                    let pos = [chunk.0 * 16 + x as i32, y, chunk.1 * 16 + z as i32];
                    let distance = pos
                        .iter()
                        .map(|&axis| (f64::from(axis) + 0.5).powi(2))
                        .sum::<f64>();
                    if closest.is_none_or(|(_, best)| distance < best) {
                        closest = Some((pos, distance));
                    }
                }
            }
        }
        closest.map(|(pos, _)| pos)
    }
}
