use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use calcite_nbt::{Compound, Tag};
use calcite_random::{
    RandomSource, XoroshiroRandom, seed_from_hash_of, upgrade_seed_to_128bit_unmixed,
};

use calcite_codec::{
    DataResult, Fields, Message, Number, as_number, boolean, field, int, map, not_a_list,
    optional_field,
};

use crate::saved_data::write_saved_data;
use crate::saved_maps::{Parsed, decode_entries, identifier_key, map_entry, map_result};

pub const RANDOM_SEQUENCES_FILE: &str = "random_sequences";
const SEED_SIZE_ERROR: &str = "Input is not a list of 2 longs";

#[derive(Clone)]
pub struct RandomSequences {
    salt: i32,
    include_world_seed: bool,
    include_sequence_id: bool,
    sequences: BTreeMap<String, XoroshiroRandom>,
    dirty: bool,
}

pub struct SequenceRandom<'a> {
    sequences: &'a mut RandomSequences,
    key: String,
    world_seed: i64,
}

impl SequenceRandom<'_> {
    fn random(&mut self) -> &mut XoroshiroRandom {
        self.sequences.dirty = true;
        self.sequences
            .sequences
            .get_mut(&self.key)
            .expect("a sequence stays while it is drawn from")
    }

    pub fn next_int_bounded(&mut self, bound: i32) -> i32 {
        self.random().next_int_bounded(bound)
    }

    pub fn next_float(&mut self) -> f32 {
        self.random().next_float()
    }

    pub fn next_boolean(&mut self) -> bool {
        self.random().next_boolean()
    }

    pub fn other(&mut self, key: &str) -> SequenceRandom<'_> {
        self.sequences.get(key, self.world_seed)
    }
}

impl RandomSequences {
    pub fn load(saved: Option<&Compound>) -> Parsed<RandomSequences> {
        match saved {
            None => Parsed {
                value: RandomSequences::fresh(),
                problem: None,
            },
            Some(saved) => Parsed::of(RandomSequences::decode(saved), RandomSequences::fresh),
        }
    }

    fn fresh() -> RandomSequences {
        RandomSequences {
            salt: 0,
            include_world_seed: true,
            include_sequence_id: true,
            sequences: BTreeMap::new(),
            dirty: true,
        }
    }

    fn decode(saved: &Compound) -> DataResult<'_, RandomSequences> {
        let mut fields = Fields::new();
        let salt = fields.take(field(saved, "salt", int));
        let include_world_seed = fields.take(optional_field(saved, "include_world_seed", boolean));
        let include_sequence_id =
            fields.take(optional_field(saved, "include_sequence_id", boolean));
        let sequences = fields.take(field(saved, "sequences", |tag| {
            map(tag).flat_map(|sequences| map_result(decode_entries(sequences, sequence)))
        }));
        fields.finish(|| {
            Some(RandomSequences {
                salt: salt?,
                include_world_seed: include_world_seed?.unwrap_or(true),
                include_sequence_id: include_sequence_id?.unwrap_or(true),
                sequences: sequences?.into_iter().collect(),
                dirty: false,
            })
        })
    }

    pub fn get(&mut self, key: &str, world_seed: i64) -> SequenceRandom<'_> {
        if !self.sequences.contains_key(key) {
            let sequence = create(
                key,
                world_seed,
                self.salt,
                self.include_world_seed,
                self.include_sequence_id,
            );
            self.sequences.insert(key.to_owned(), sequence);
        }
        SequenceRandom {
            sequences: self,
            key: key.to_owned(),
            world_seed,
        }
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.sequences.keys().map(String::as_str)
    }

    pub fn set_seed_defaults(
        &mut self,
        salt: i32,
        include_world_seed: bool,
        include_sequence_id: bool,
    ) {
        self.salt = salt;
        self.include_world_seed = include_world_seed;
        self.include_sequence_id = include_sequence_id;
    }

    pub fn clear(&mut self) -> usize {
        let count = self.sequences.len();
        self.sequences.clear();
        count
    }

    pub fn reset(&mut self, key: &str, world_seed: i64) {
        self.reset_with(
            key,
            world_seed,
            self.salt,
            self.include_world_seed,
            self.include_sequence_id,
        );
    }

    pub fn reset_with(
        &mut self,
        key: &str,
        world_seed: i64,
        salt: i32,
        include_world_seed: bool,
        include_sequence_id: bool,
    ) {
        let sequence = create(
            key,
            world_seed,
            salt,
            include_world_seed,
            include_sequence_id,
        );
        self.sequences.insert(key.to_owned(), sequence);
    }

    pub fn save_if_dirty(&mut self, folder: &Path) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        self.dirty = false;
        let mut data = Compound::new();
        data.insert("salt".to_owned(), Tag::Int(self.salt));
        if !self.include_world_seed {
            data.insert("include_world_seed".to_owned(), Tag::Byte(0));
        }
        if !self.include_sequence_id {
            data.insert("include_sequence_id".to_owned(), Tag::Byte(0));
        }
        let mut sequences = Compound::new();
        for (key, random) in &self.sequences {
            let mut sequence = Compound::new();
            sequence.insert("source".to_owned(), Tag::LongArray(random.parts().to_vec()));
            sequences.insert(key.clone(), Tag::Compound(sequence));
        }
        data.insert("sequences".to_owned(), Tag::Compound(sequences));
        write_saved_data(folder, RANDOM_SEQUENCES_FILE, data)
    }
}

fn create(
    key: &str,
    world_seed: i64,
    salt: i32,
    include_world_seed: bool,
    include_sequence_id: bool,
) -> XoroshiroRandom {
    let seed = if include_world_seed { world_seed } else { 0 } ^ i64::from(salt);
    let mut seed = upgrade_seed_to_128bit_unmixed(seed);
    if include_sequence_id {
        let hashed = seed_from_hash_of(key);
        seed = seed.xor(hashed.lo, hashed.hi);
    }
    XoroshiroRandom::from_seed128(seed.mixed())
}

fn sequence(key: &str, tag: &Tag) -> (Option<(String, XoroshiroRandom)>, Option<String>) {
    map_entry(
        identifier_key(key),
        map(tag).flat_map(|sequence| field(sequence, "source", source)),
    )
}

fn source(tag: &Tag) -> DataResult<'_, XoroshiroRandom> {
    let longs: Vec<i64> = match tag {
        Tag::LongArray(values) => values.clone(),
        Tag::List(values) => match values
            .iter()
            .map(|value| as_number(value).map(Number::long_value))
            .collect()
        {
            Some(longs) => longs,
            None => {
                return DataResult::error(move || format!("Some elements are not longs: {tag}"));
            }
        },
        Tag::ByteArray(values) => values.iter().map(|value| i64::from(*value)).collect(),
        Tag::IntArray(values) => values.iter().map(|value| i64::from(*value)).collect(),
        other => return not_a_list(other),
    };
    match longs.as_slice() {
        [lo, hi] => DataResult::Success(XoroshiroRandom::from_parts(*lo, *hi)),
        [lo, hi, ..] => DataResult::Error(
            Message::new(|| SEED_SIZE_ERROR.to_owned()),
            Some(XoroshiroRandom::from_parts(*lo, *hi)),
        ),
        _ => DataResult::fixed(SEED_SIZE_ERROR),
    }
}
