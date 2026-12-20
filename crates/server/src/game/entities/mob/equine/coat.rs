use calcite_data::entity_data_ids::HORSE_DATA_ID_TYPE_VARIANT;
use calcite_protocol::play::EntityValue;

use super::{Breed, equine};
use crate::game::entities::data::SynchedData;
use crate::game::entities::entity::Entity;

pub const COATS: [&str; 7] = [
    "white",
    "creamy",
    "chestnut",
    "brown",
    "black",
    "gray",
    "dark_brown",
];
pub const MARKINGS: i32 = 5;
const COAT_MASK: i32 = 0xFF;
const MARKINGS_MASK: i32 = 0xFF00;
const MARKINGS_SHIFT: i32 = 8;
const KEEP_MARKINGS: i32 = -256;

pub fn variant_and_markings(variant: i32, markings: i32) -> i32 {
    variant & COAT_MASK | markings << MARKINGS_SHIFT & MARKINGS_MASK
}

fn type_variant(data: &SynchedData) -> i32 {
    data.int(HORSE_DATA_ID_TYPE_VARIANT)
}

pub fn coat(data: &SynchedData) -> i32 {
    (type_variant(data) & COAT_MASK).rem_euclid(COATS.len() as i32)
}

pub fn markings(data: &SynchedData) -> i32 {
    ((type_variant(data) & MARKINGS_MASK) >> MARKINGS_SHIFT).rem_euclid(MARKINGS)
}

fn is_horse(entity: &Entity) -> bool {
    equine(entity).is_some_and(|equine| equine.breed == Breed::Horse)
}

pub fn set_coat(entity: &mut Entity, coat: i32) {
    if !is_horse(entity) {
        return;
    }
    let variant = coat & COAT_MASK | type_variant(&entity.data) & KEEP_MARKINGS;
    entity
        .data
        .set(HORSE_DATA_ID_TYPE_VARIANT, EntityValue::Int(variant));
}

pub fn coat_name(entity: &Entity) -> Option<&'static str> {
    is_horse(entity).then(|| COATS[coat(&entity.data) as usize])
}
