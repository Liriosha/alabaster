use std::mem;

use calcite_java::ShortOpenHashSet;

use super::Pos;

#[derive(Default)]
pub struct Changes {
    chunks: Vec<ChunkChanges>,
    index: crate::world::pos_hash::PosMap<(i32, i32), usize>,
}

pub struct ChunkChanges {
    pub chunk: (i32, i32),
    pub sections: Vec<Option<ShortOpenHashSet>>,
}

impl Changes {
    pub fn block_changed(&mut self, [x, y, z]: Pos, min_y: i32, sections: usize) {
        let chunk = (x >> 4, z >> 4);
        let index = *self.index.entry(chunk).or_insert_with(|| {
            self.chunks.push(ChunkChanges {
                chunk,
                sections: (0..sections).map(|_| None).collect(),
            });
            self.chunks.len() - 1
        });
        let Some(section) = usize::try_from((y - min_y) >> 4)
            .ok()
            .and_then(|section| self.chunks[index].sections.get_mut(section))
        else {
            return;
        };
        section
            .get_or_insert_with(ShortOpenHashSet::default)
            .insert(section_relative([x, y, z]));
    }

    pub fn take(&mut self) -> Vec<ChunkChanges> {
        self.index.clear();
        mem::take(&mut self.chunks)
    }
}

fn section_relative([x, y, z]: Pos) -> i16 {
    ((x & 15) << 8 | (z & 15) << 4 | (y & 15)) as i16
}

pub fn section_block([x, y, z]: Pos, packed: i16) -> Pos {
    let packed = i32::from(packed);
    [
        x << 4 | (packed >> 8 & 15),
        y << 4 | (packed & 15),
        z << 4 | (packed >> 4 & 15),
    ]
}
