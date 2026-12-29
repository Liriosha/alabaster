use super::blender::{Blender, BlendingOutput};
use crate::context::ContextSampler;
use crate::volume::Volume;

pub struct BlendColumns<'b> {
    blender: &'b Blender,
    min_cell: [i32; 2],
    count: [i32; 2],
    values: Vec<f32>,
    pick: fn(BlendingOutput) -> f32,
}

pub struct BlendOutput<'b> {
    pub blender: &'b Blender,
    pub alpha: BlendColumns<'b>,
    pub offset: BlendColumns<'b>,
}

impl<'b> BlendOutput<'b> {
    pub fn new(blender: &'b Blender, volume: &Volume) -> BlendOutput<'b> {
        let min_cell = [volume.min_x >> 2, volume.min_z >> 2];
        let max_cell = [(volume.max_x() >> 2) + 1, (volume.max_z() >> 2) + 1];
        let count = [max_cell[0] - min_cell[0] + 1, max_cell[1] - min_cell[1] + 1];
        let columns = |pick| BlendColumns {
            blender,
            min_cell,
            count,
            values: Vec::new(),
            pick,
        };
        let mut alpha = columns(|output: BlendingOutput| output.alpha);
        let mut offset = columns(|output: BlendingOutput| output.offset);
        for cell_z in 0..count[1] {
            for cell_x in 0..count[0] {
                let output = blender
                    .offset_and_factor((min_cell[0] + cell_x) << 2, (min_cell[1] + cell_z) << 2);
                alpha.values.push(output.alpha);
                offset.values.push(output.offset);
            }
        }
        BlendOutput {
            blender,
            alpha,
            offset,
        }
    }
}

impl BlendColumns<'_> {
    fn index(&self, block_x: i32, block_z: i32) -> Option<usize> {
        let relative_x = (block_x >> 2) - self.min_cell[0];
        let relative_z = (block_z >> 2) - self.min_cell[1];
        let inside = relative_x >= 0
            && relative_z >= 0
            && relative_x < self.count[0]
            && relative_z < self.count[1];
        inside.then_some((relative_x + relative_z * self.count[0]) as usize)
    }
}

impl ContextSampler for BlendColumns<'_> {
    fn sample(&self, x: i32, _y: i32, z: i32) -> f32 {
        match self.index(x, z) {
            Some(index) => self.values[index],
            None => (self.pick)(self.blender.offset_and_factor(x, z)),
        }
    }
}
