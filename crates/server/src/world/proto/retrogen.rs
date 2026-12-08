use calcite_nbt::{Compound, Tag};
use calcite_worldgen::retrogen::Retrogen;

use crate::world::chunk_map::ChunkStatus;

const KEY: &str = "below_zero_retrogen";
const TARGET: &str = "target_status";
const MISSING_BEDROCK: &str = "missing_bedrock";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedRetrogen {
    pub target: ChunkStatus,
    missing_bedrock: Vec<i64>,
}

impl SavedRetrogen {
    pub fn read(nbt: &Compound) -> Option<SavedRetrogen> {
        let saved = nbt.compound(KEY)?;
        let name = saved.string(TARGET)?;
        let target = match name.contains(':') {
            true => ChunkStatus::named(name),
            false => ChunkStatus::named(&format!("minecraft:{name}")),
        }
        .filter(|&status| status != ChunkStatus::Empty)?;
        let mut missing_bedrock = saved
            .get(MISSING_BEDROCK)
            .and_then(longs)
            .unwrap_or_default();
        while missing_bedrock.last() == Some(&0) {
            missing_bedrock.pop();
        }
        Some(SavedRetrogen {
            target,
            missing_bedrock,
        })
    }

    pub fn write(&self, tag: &mut Compound) {
        let mut saved = Compound::new();
        saved.insert(
            TARGET.to_owned(),
            Tag::String(self.target.name().to_owned()),
        );
        if !self.missing_bedrock.is_empty() {
            saved.insert(
                MISSING_BEDROCK.to_owned(),
                Tag::LongArray(self.missing_bedrock.clone()),
            );
        }
        tag.insert(KEY.to_owned(), Tag::Compound(saved));
    }

    pub fn raw(&self) -> Retrogen {
        Retrogen::new(
            self.missing_bedrock
                .iter()
                .map(|&word| word as u64)
                .collect(),
        )
    }
}

fn longs(tag: &Tag) -> Option<Vec<i64>> {
    match tag {
        Tag::LongArray(longs) => Some(longs.clone()),
        Tag::IntArray(ints) => Some(ints.iter().map(|&int| i64::from(int)).collect()),
        Tag::ByteArray(bytes) => Some(bytes.iter().map(|&byte| i64::from(byte)).collect()),
        Tag::List(list) => list.iter().map(Tag::long_value).collect(),
        _ => None,
    }
}
