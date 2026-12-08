use calcite_data::BlockState;

use crate::aquifer::Aquifer;
use crate::chunk::HeightmapKind;
use crate::random_state::RandomState;
use crate::terrain::NoiseGenerator;
use crate::volume::Volume;

pub struct NoiseColumn {
    pub min_y: i32,
    pub blocks: Vec<BlockState>,
}

impl NoiseColumn {
    pub fn block(&self, y: i32) -> BlockState {
        let index = y - self.min_y;
        if index < 0 || index as usize >= self.blocks.len() {
            BlockState::AIR
        } else {
            self.blocks[index as usize]
        }
    }
}

impl NoiseGenerator {
    pub fn base_height(
        &self,
        state: &RandomState,
        [x, z]: [i32; 2],
        [min_y, height]: [i32; 2],
        kind: HeightmapKind,
    ) -> i32 {
        self.iterate_column(
            state,
            [x, z],
            [min_y, height],
            |block| kind.is_opaque(block),
            None,
        )
        .unwrap_or(min_y)
    }

    pub fn base_column(
        &self,
        state: &RandomState,
        [x, z]: [i32; 2],
        [min_y, height]: [i32; 2],
    ) -> NoiseColumn {
        let mut column = NoiseColumn {
            min_y,
            blocks: Vec::new(),
        };
        self.iterate_column(state, [x, z], [min_y, height], |_| false, Some(&mut column));
        column
    }

    fn iterate_column(
        &self,
        state: &RandomState,
        [x, z]: [i32; 2],
        [level_min_y, level_height]: [i32; 2],
        mut stop: impl FnMut(BlockState) -> bool,
        mut column: Option<&mut NoiseColumn>,
    ) -> Option<i32> {
        let settings = self.settings();
        let min_y = settings.min_y.max(level_min_y);
        let height = (settings.min_y + settings.height).min(level_min_y + level_height) - min_y;
        if height <= 0 {
            return None;
        }
        let volume = Volume::blocks([1, height, 1], [x, min_y, z]);
        if let Some(column) = column.as_deref_mut() {
            column.min_y = min_y;
            column.blocks = vec![BlockState::AIR; height as usize];
        }
        let mut samplers = state.cached_context();
        let mut aquifer = Aquifer::new(state, &mut samplers, self.fluid_picker, &volume);
        let mut density = samplers.take(volume.len());
        state.sample_volume(&mut samplers, state.final_density(), &mut density, &volume);
        let mut height_found = None;
        for y in (0..height).rev() {
            let block_y = volume.block_y(y);
            let value = f64::from(density[volume.index(0, y, 0)]);
            let block = aquifer
                .compute_substance(state, &mut samplers, [x, block_y, z], value)
                .unwrap_or(self.default_block);
            if let Some(column) = column.as_deref_mut() {
                column.blocks[y as usize] = block;
            }
            if stop(block) {
                height_found = Some(block_y + 1);
                break;
            }
        }
        samplers.give(density);
        state.release_context(samplers);
        height_found
    }
}
