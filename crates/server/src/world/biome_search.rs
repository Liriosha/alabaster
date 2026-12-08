use std::sync::Arc;

use super::Level;
use super::blocks::Pos;
use super::portal_forcer::spiral_around;

pub struct BiomeSearch {
    pub radius: i32,
    pub horizontal_step: i32,
    pub vertical_step: i32,
}

impl Level {
    pub fn find_closest_biome_3d(
        &self,
        allowed: impl Fn(u32) -> bool,
        origin: Pos,
        search: &BiomeSearch,
    ) -> Option<(Pos, u32)> {
        let noise = Arc::clone(self.generator.worldgen()?);
        let candidates: Vec<u32> = noise
            .possible_biomes()
            .into_iter()
            .filter(|&biome| allowed(biome))
            .collect();
        if candidates.is_empty() {
            return None;
        }
        let level = self.link.as_ref()?.level();
        let min_y = self.dimension_type.min_y;
        let max_y = min_y + self.dimension_type.height - 1;
        let sample_ys = out_from_origin(origin[1], min_y + 1, max_y + 1, search.vertical_step);
        let sample_radius = search.radius.div_euclid(search.horizontal_step);
        for [column_x, _, column_z] in spiral_around([0, 0, 0], sample_radius) {
            let block_x = origin[0] + column_x * search.horizontal_step;
            let block_z = origin[2] + column_z * search.horizontal_step;
            for &block_y in &sample_ys {
                let biome = noise.noise_biome(level, [block_x >> 2, block_y >> 2, block_z >> 2]);
                if candidates.contains(&biome) {
                    return Some(([block_x, block_y, block_z], biome));
                }
            }
        }
        None
    }
}

fn out_from_origin(origin: i32, lower: i32, upper: i32, step: i32) -> Vec<i32> {
    let center = origin.clamp(lower, upper);
    let mut values = Vec::new();
    let mut cursor = center;
    loop {
        let distance = (center - cursor).abs();
        if center - distance < lower && center + distance > upper {
            return values;
        }
        values.push(cursor);
        cursor = next_out_from_origin(center, cursor, lower, upper, step);
    }
}

fn next_out_from_origin(center: i32, cursor: i32, lower: i32, upper: i32, step: i32) -> i32 {
    let previous_was_negative = cursor <= center;
    let distance = (center - cursor).abs();
    let can_move_positive = center + distance + step <= upper;
    if !previous_was_negative || !can_move_positive {
        let attempted = center - distance - if previous_was_negative { step } else { 0 };
        if attempted >= lower {
            return attempted;
        }
    }
    center + distance + step
}
