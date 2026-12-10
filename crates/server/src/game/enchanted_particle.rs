use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use calcite_codec::json_nbt::convert;
use calcite_items::{Stored, decode_typed_particle, write_particle};
use calcite_java::json::parse_strict;
use calcite_protocol::write_varint;

use crate::log;

type Known = HashMap<usize, &'static [u8]>;

static PARTICLES: OnceLock<Mutex<Known>> = OnceLock::new();

fn encoded(json: &'static str) -> Vec<u8> {
    let mut bytes = Vec::new();
    let tag = parse_strict(json).ok().map(|element| convert(&element));
    match tag
        .as_ref()
        .map(|tag| decode_typed_particle(&Stored, tag).into_result())
    {
        Some(Ok((kind, value))) => write_particle(kind, &value, &mut bytes),
        Some(Err(message)) => {
            log::warn(&format!(
                "An enchantment particle falls back to the first particle type: {message}"
            ));
            write_varint(&mut bytes, 0);
        }
        None => write_varint(&mut bytes, 0),
    }
    bytes
}

pub fn particle_bytes(json: &'static str) -> &'static [u8] {
    let mut known = PARTICLES
        .get_or_init(Mutex::default)
        .lock()
        .expect("encoding a particle never panics");
    known
        .entry(json.as_ptr() as usize)
        .or_insert_with(|| Box::leak(encoded(json).into_boxed_slice()))
}
