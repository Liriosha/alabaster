use crate::chunk::{HeightmapKind, ProtoChunk};
use crate::tags::BlockTag;

const HORIZONTAL: [[i32; 2]; 4] = [[0, -1], [1, 0], [0, 1], [-1, 0]];

pub fn generate_border_ticks(chunk: &mut ProtoChunk, neighbour_is_old: impl Fn([i32; 2]) -> bool) {
    let Some(area) = chunk.old_area() else {
        return;
    };
    let leaves = BlockTag::load("minecraft:leaves");
    let (old_min_y, old_max_y) = (area.min_y, area.max_y());
    for x in 0..16 {
        for z in 0..16 {
            for y in [old_min_y - 1, old_min_y, old_max_y, old_max_y + 1] {
                border_tick(chunk, &leaves, [x, y, z]);
            }
        }
    }
    for step @ [step_x, step_z] in HORIZONTAL {
        if neighbour_is_old(step) {
            continue;
        }
        let (min_x, max_x) = (
            if step_x == 1 { 15 } else { 0 },
            if step_x == -1 { 0 } else { 15 },
        );
        let (min_z, max_z) = (
            if step_z == 1 { 15 } else { 0 },
            if step_z == -1 { 0 } else { 15 },
        );
        for x in min_x..=max_x {
            for z in min_z..=max_z {
                let max_y = old_max_y.min(chunk.height_at(HeightmapKind::MotionBlocking, x, z)) + 1;
                for y in old_min_y..max_y {
                    border_tick(chunk, &leaves, [x, y, z]);
                }
            }
        }
    }
}

fn border_tick(chunk: &mut ProtoChunk, leaves: &BlockTag, [x, y, z]: [i32; 3]) {
    let state = chunk.block_state(x, y, z);
    if leaves.contains(state.block()) {
        chunk.mark_for_post_processing(x, y, z);
    }
    if state.has_fluid() {
        chunk.mark_for_post_processing(x, y, z);
    }
}
