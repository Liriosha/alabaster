use crate::context::SamplerContext;
use crate::mth::{lerp, lerp3};
use crate::sampler::{NodeId, Program};
use crate::volume::Volume;

pub(crate) struct Cells {
    pub xz: i32,
    pub y: i32,
    pub inverse_xz: f32,
    pub inverse_y: f32,
}

impl Program {
    pub(crate) fn sample_interpolated(
        &self,
        ctx: &mut SamplerContext,
        input: NodeId,
        [cell_xz, cell_y]: [i32; 2],
        x: i32,
        y: i32,
        z: i32,
    ) -> f32 {
        let in_x = x.rem_euclid(cell_xz);
        let in_y = y.rem_euclid(cell_y);
        let in_z = z.rem_euclid(cell_xz);
        if in_x == 0 && in_y == 0 && in_z == 0 {
            return self.sample(ctx, input, x, y, z);
        }
        let volume = Volume {
            size_x: 2,
            size_y: 2,
            size_z: 2,
            min_x: x.wrapping_sub(in_x),
            min_y: y.wrapping_sub(in_y),
            min_z: z.wrapping_sub(in_z),
            step_x: cell_xz,
            step_y: cell_y,
            step_z: cell_xz,
        };
        let mut corners = ctx.take(8);
        self.sample_volume(ctx, input, &mut corners, &volume);
        let at = |cx: i32, cy: i32, cz: i32| corners[volume.index(cx, cy, cz)];
        let value = lerp3(
            in_x as f32 / cell_xz as f32,
            in_y as f32 / cell_y as f32,
            in_z as f32 / cell_xz as f32,
            at(0, 0, 0),
            at(1, 0, 0),
            at(0, 1, 0),
            at(1, 1, 0),
            at(0, 0, 1),
            at(1, 0, 1),
            at(0, 1, 1),
            at(1, 1, 1),
        );
        ctx.give(corners);
        value
    }

    pub(crate) fn interpolated_volume(
        &self,
        ctx: &mut SamplerContext,
        input: NodeId,
        cells: &Cells,
        out: &mut [f32],
        volume: &Volume,
    ) {
        let aligned = (volume.step_x == cells.xz || volume.size_x == 1)
            && (volume.step_y == cells.y || volume.size_y == 1)
            && (volume.step_z == cells.xz || volume.size_z == 1)
            && volume.min_x.rem_euclid(cells.xz) == 0
            && volume.min_y.rem_euclid(cells.y) == 0
            && volume.min_z.rem_euclid(cells.xz) == 0;
        if aligned {
            self.sample_volume(ctx, input, out, volume);
        } else if volume.step_x == 1 && volume.step_y == 1 && volume.step_z == 1 {
            self.interpolate_blocks(ctx, input, cells, out, volume);
        } else {
            let blocks = Volume {
                size_x: volume.size_x * volume.step_x,
                size_y: volume.size_y * volume.step_y,
                size_z: volume.size_z * volume.step_z,
                step_x: 1,
                step_y: 1,
                step_z: 1,
                ..*volume
            };
            let mut block_values = ctx.take(blocks.len());
            self.interpolate_blocks(ctx, input, cells, &mut block_values, &blocks);
            for z in 0..volume.size_z {
                for x in 0..volume.size_x {
                    for y in 0..volume.size_y {
                        out[volume.index(x, y, z)] = block_values
                            [blocks.index(x * volume.step_x, y * volume.step_y, z * volume.step_z)];
                    }
                }
            }
            ctx.give(block_values);
        }
    }

    fn interpolate_blocks(
        &self,
        ctx: &mut SamplerContext,
        input: NodeId,
        cells: &Cells,
        out: &mut [f32],
        volume: &Volume,
    ) {
        let min_cell = [
            volume.min_x.div_euclid(cells.xz),
            volume.min_y.div_euclid(cells.y),
            volume.min_z.div_euclid(cells.xz),
        ];
        let max_cell = [
            volume.max_x().div_euclid(cells.xz),
            volume.max_y().div_euclid(cells.y),
            volume.max_z().div_euclid(cells.xz),
        ];
        let count_x = max_cell[0] - min_cell[0] + 1;
        let count_y = max_cell[1] - min_cell[1] + 1;
        let count_z = max_cell[2] - min_cell[2] + 1;
        let extend = |max: i32, size: i32, count: i32| {
            if max.rem_euclid(size) == 0 {
                count
            } else {
                count + 1
            }
        };
        let cell_volume = Volume {
            size_x: extend(volume.max_x(), cells.xz, count_x),
            size_y: extend(volume.max_y(), cells.y, count_y),
            size_z: extend(volume.max_z(), cells.xz, count_z),
            min_x: min_cell[0].wrapping_mul(cells.xz),
            min_y: min_cell[1].wrapping_mul(cells.y),
            min_z: min_cell[2].wrapping_mul(cells.xz),
            step_x: cells.xz,
            step_y: cells.y,
            step_z: cells.xz,
        };
        let mut corners = ctx.take(cell_volume.len());
        self.sample_volume(ctx, input, &mut corners, &cell_volume);
        let at = |x: i32, y: i32, z: i32| corners[cell_volume.index(x, y, z)];
        for cell_z in 0..count_z {
            let next_z = (cell_z + 1).min(cell_volume.size_z - 1);
            for cell_x in 0..count_x {
                let next_x = (cell_x + 1).min(cell_volume.size_x - 1);
                let mut v000 = at(cell_x, 0, cell_z);
                let mut v100 = at(next_x, 0, cell_z);
                let mut v001 = at(cell_x, 0, next_z);
                let mut v101 = at(next_x, 0, next_z);
                for cell_y in 0..count_y {
                    let next_y = (cell_y + 1).min(cell_volume.size_y - 1);
                    let v010 = at(cell_x, next_y, cell_z);
                    let v110 = at(next_x, next_y, cell_z);
                    let v011 = at(cell_x, next_y, next_z);
                    let v111 = at(next_x, next_y, next_z);
                    let corner = Corner {
                        x: cell_volume.block_x(cell_x).wrapping_sub(volume.min_x),
                        y: cell_volume.block_y(cell_y).wrapping_sub(volume.min_y),
                        z: cell_volume.block_z(cell_z).wrapping_sub(volume.min_z),
                    };
                    fill_cell(
                        out,
                        volume,
                        cells,
                        &corner,
                        [v000, v100, v010, v110, v001, v101, v011, v111],
                    );
                    v000 = v010;
                    v100 = v110;
                    v001 = v011;
                    v101 = v111;
                }
            }
        }
        ctx.give(corners);
    }
}

struct Corner {
    x: i32,
    y: i32,
    z: i32,
}

fn fill_cell(out: &mut [f32], volume: &Volume, cells: &Cells, corner: &Corner, values: [f32; 8]) {
    let [v000, v100, v010, v110, v001, v101, v011, v111] = values;
    let x0 = 0.max(-corner.x);
    let y0 = 0.max(-corner.y);
    let z0 = 0.max(-corner.z);
    let x1 = cells.xz.min(volume.size_x - corner.x) - 1;
    let y1 = cells.y.min(volume.size_y - corner.y) - 1;
    let z1 = cells.xz.min(volume.size_z - corner.z) - 1;
    for z in z0..=z1 {
        let output_z = corner.z + z;
        let alpha_z = z as f32 * cells.inverse_xz;
        let v00 = lerp(alpha_z, v000, v001);
        let v01 = lerp(alpha_z, v010, v011);
        let v10 = lerp(alpha_z, v100, v101);
        let v11 = lerp(alpha_z, v110, v111);
        for x in x0..=x1 {
            let output_x = corner.x + x;
            let alpha_x = x as f32 * cells.inverse_xz;
            let bottom = lerp(alpha_x, v00, v10);
            let top = lerp(alpha_x, v01, v11);
            let step = (top - bottom) * cells.inverse_y;
            let mut value = bottom + step * y0 as f32;
            let start = volume.index(output_x, corner.y + y0, output_z);
            for slot in out[start..].iter_mut().take((y1 - y0 + 1).max(0) as usize) {
                *slot = value;
                value += step;
            }
        }
    }
}
