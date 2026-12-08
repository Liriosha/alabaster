use std::sync::atomic::{AtomicBool, Ordering};

use calcite_data::BlockState;

use crate::base_column::NoiseColumn;
use crate::biome::{Biome, biome};
use crate::chunk::HeightmapKind;
use crate::providers::GeneratorShape;

pub const FLAT_SHAPE: GeneratorShape = GeneratorShape {
    min_y: 0,
    height: 384,
    sea_level: -63,
    legacy_random_source: false,
};

pub struct FlatTerrain {
    layers: Vec<BlockState>,
    biome: Biome,
    lakes: bool,
    decoration: bool,
    adjusted: AtomicBool,
}

impl FlatTerrain {
    pub fn new(
        layers: Vec<BlockState>,
        biome: Biome,
        lakes: bool,
        decoration: bool,
    ) -> FlatTerrain {
        FlatTerrain {
            layers,
            biome,
            lakes,
            decoration,
            adjusted: AtomicBool::new(false),
        }
    }

    pub fn biome(&self) -> Biome {
        self.biome
    }

    pub fn lakes(&self) -> bool {
        self.lakes
    }

    pub fn decorates(&self) -> bool {
        let air = crate::block!("minecraft:air");
        let void = self.layers.iter().all(|state| state.block() == air);
        self.decoration && (!void || self.biome == biome("minecraft:the_void"))
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    pub fn adjust(&self) {
        self.adjusted.store(true, Ordering::Release);
    }

    fn layer(&self, index: usize) -> Option<BlockState> {
        let state = self.layers[index];
        let filled = !self.adjusted.load(Ordering::Acquire)
            || HeightmapKind::MotionBlocking.is_opaque(state);
        filled.then_some(state)
    }

    pub fn terrain_layers(&self, height: usize) -> impl Iterator<Item = (usize, BlockState)> + '_ {
        (0..self.layers.len().min(height))
            .filter_map(|index| self.layer(index).map(|state| (index, state)))
    }

    pub fn fill_layers(&self) -> impl Iterator<Item = (usize, BlockState)> + '_ {
        self.layers
            .iter()
            .enumerate()
            .filter(|(_, state)| !HeightmapKind::MotionBlocking.is_opaque(**state))
            .map(|(index, state)| (index, *state))
    }

    pub fn base_height(&self, kind: HeightmapKind, [min_y, height]: [i32; 2]) -> i32 {
        let max_y = min_y + height - 1;
        let top = (self.layers.len() as i64 - 1).min(i64::from(max_y));
        let mut index = top;
        while index >= 0 {
            if self
                .layer(index as usize)
                .is_some_and(|state| kind.is_opaque(state))
            {
                return min_y + index as i32 + 1;
            }
            index -= 1;
        }
        min_y
    }

    pub fn base_column(&self, [min_y, height]: [i32; 2]) -> NoiseColumn {
        let count = self.layers.len().min(height.max(0) as usize);
        let blocks = (0..count)
            .map(|index| self.layer(index).unwrap_or(BlockState::AIR))
            .collect();
        NoiseColumn { min_y, blocks }
    }
}
