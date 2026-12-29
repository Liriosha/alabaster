use calcite_data::attribute_ids::{JUMP_STRENGTH, MAX_HEALTH, MOVEMENT_SPEED};
use calcite_data::entity_data_ids::HORSE_DATA_ID_TYPE_VARIANT;
use calcite_data::{entity_type_id, entity_types};
use calcite_parity::{compare_lines, run_java};
use calcite_protocol::play::EntityValue;
use calcite_random::LegacyRandom;

use super::super::{create_mob, mob_mut, state};
use super::{Breed, Parent, draw_foal};
use crate::game::entities::entity::Entity;

const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");
const SEEDS: i32 = 400;
const STATS: [[f64; 4]; 3] = [
    [15.0, 30.0, 22.5, 40.0],
    [0.4, 1.0, 0.7, 1.2],
    [0.1125, 0.3375, 0.225, 0.05],
];

fn horse(variant: i32, pick: usize) -> Entity {
    equine(super::HORSE, variant, pick)
}

fn equine(name: &str, variant: i32, pick: usize) -> Entity {
    let kind = entity_type_id(name).expect("vanilla has the breed");
    let mut entity = create_mob(kind, 1).expect("horses can be created");
    if name == super::HORSE {
        entity
            .data
            .set(HORSE_DATA_ID_TYPE_VARIANT, EntityValue::Int(variant));
    }
    let attributes = &mut mob_mut(&mut entity.behavior).living.attributes;
    for (attribute, values) in [MAX_HEALTH, JUMP_STRENGTH, MOVEMENT_SPEED]
        .into_iter()
        .zip(STATS)
    {
        attributes.set_base(attribute, values[pick]);
    }
    entity
}

fn describe(mother: &Entity, father: &Entity, seed: i32) -> String {
    let attributes = &state(mother).expect("a horse is a mob").living.attributes;
    let breed = Breed::of_type(mother.kind).expect("parents are equines");
    let parent = Parent {
        breed,
        data: &mother.data,
        attributes,
    };
    let mut random = LegacyRandom::new(i64::from(seed));
    let foal = draw_foal(&mut random, &parent, father).expect("these breeds have foals");
    let kind = entity_type_id(foal.breed.type_name()).expect("the foal type exists");
    let variant = foal
        .variant
        .map_or("none".to_owned(), |variant| variant.to_string());
    let stats = foal.stats.expect("these foals mix their parents' stats");
    format!(
        "{} {variant} {} {} {}",
        entity_types()[kind].name,
        bits(stats[0]),
        bits(stats[1]),
        bits(stats[2])
    )
}

fn bits(value: f64) -> String {
    (value.to_bits() as i64).to_string()
}

#[test]
fn foals_match_vanilla() {
    let mut ours = Vec::new();
    for seed in 0..SEEDS {
        let mother = horse((seed % 7) | ((seed % 5) << 8), (seed % 4) as usize);
        let father = horse(
            ((seed * 3 + 1) % 7) | (((seed / 5) % 5) << 8),
            ((seed / 4) % 4) as usize,
        );
        let donkey = equine(super::DONKEY, 0, ((seed / 16) % 4) as usize);
        let jack = equine(super::DONKEY, 0, (seed % 4) as usize);
        for (parent, partner) in [
            (&mother, &father),
            (&donkey, &father),
            (&donkey, &jack),
            (&mother, &jack),
        ] {
            ours.push(format!("{seed} {}", describe(parent, partner, seed)));
        }
    }
    let vanilla = run_java(MANIFEST_DIR, "tests/FoalParity.java", &[], &[]);
    compare_lines(&vanilla, &ours);
}
