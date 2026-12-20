use calcite_java::LongOpenHashSet;

use crate::generate::StructureStart;
use crate::geometry::BoundingBox;

const REFERENCE_RANGE: i32 = 8;

#[derive(Clone, Default)]
pub struct References {
    entries: Vec<(usize, LongOpenHashSet)>,
}

impl References {
    pub fn add(&mut self, structure: usize, chunk: [i32; 2]) {
        let index = match self
            .entries
            .binary_search_by_key(&structure, |(each, _)| *each)
        {
            Ok(index) => index,
            Err(index) => {
                self.entries
                    .insert(index, (structure, LongOpenHashSet::default()));
                index
            }
        };
        self.entries[index].1.insert(chunk_key(chunk));
    }

    pub fn set(&mut self, structure: usize, chunks: &[[i32; 2]]) {
        let mut set = LongOpenHashSet::with_expected(chunks.len());
        for &chunk in chunks {
            set.insert(chunk_key(chunk));
        }
        match self
            .entries
            .binary_search_by_key(&structure, |(each, _)| *each)
        {
            Ok(index) => self.entries[index].1 = set,
            Err(index) => self.entries.insert(index, (structure, set)),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn structures(
        &self,
    ) -> impl Iterator<Item = (usize, impl Iterator<Item = [i32; 2]> + '_)> + '_ {
        self.entries
            .iter()
            .map(|(structure, chunks)| (*structure, chunks.iter().map(chunk_from_key)))
    }

    pub fn for_structure(&self, structure: usize) -> impl Iterator<Item = [i32; 2]> + '_ {
        self.entries
            .iter()
            .filter(move |(each, _)| *each == structure)
            .flat_map(|(_, chunks)| chunks.iter().map(chunk_from_key))
    }
}

pub fn chunk_key([x, z]: [i32; 2]) -> i64 {
    (i64::from(x) & 0xFFFF_FFFF) | ((i64::from(z) & 0xFFFF_FFFF) << 32)
}

pub fn chunk_from_key(key: i64) -> [i32; 2] {
    [key as i32, (key >> 32) as i32]
}

pub fn create_references<I: IntoIterator<Item = (usize, BoundingBox)>>(
    chunk: [i32; 2],
    starts_in: impl FnMut([i32; 2]) -> I,
) -> References {
    let mut references = References::default();
    add_references(&mut references, chunk, starts_in);
    references
}

pub fn add_references<I: IntoIterator<Item = (usize, BoundingBox)>>(
    references: &mut References,
    chunk: [i32; 2],
    mut starts_in: impl FnMut([i32; 2]) -> I,
) {
    let [min_x, min_z] = [chunk[0] << 4, chunk[1] << 4];
    for source_x in chunk[0] - REFERENCE_RANGE..=chunk[0] + REFERENCE_RANGE {
        for source_z in chunk[1] - REFERENCE_RANGE..=chunk[1] + REFERENCE_RANGE {
            for (structure, bb) in starts_in([source_x, source_z]) {
                if bb.intersects_xz(min_x, min_z, min_x + 15, min_z + 15) {
                    references.add(structure, [source_x, source_z]);
                }
            }
        }
    }
}

pub fn summaries(starts: &[StructureStart]) -> impl Iterator<Item = (usize, BoundingBox)> + '_ {
    starts
        .iter()
        .map(|start| (start.structure, start.bounding_box()))
}
