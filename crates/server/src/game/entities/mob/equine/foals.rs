use calcite_data::entity_data_ids::HORSE_DATA_ID_TYPE_VARIANT;
use calcite_protocol::play::EntityValue;
use calcite_random::{LegacyRandom, RandomSource};

use super::super::offspring::Inherit;
use super::super::{mob_mut, state};
use super::coat::{COATS, MARKINGS, coat, markings, variant_and_markings};
use super::stats::{OFFSPRING_STATS, offspring_stat};
use super::{Breed, equine};
use crate::game::entities::data::SynchedData;
use crate::game::entities::entity::Entity;
use crate::game::play::attributes::Attributes;

const MOTHER_COAT_ODDS: i32 = 4;
const FATHER_COAT_ODDS: i32 = 8;
const COAT_ODDS: i32 = 9;
const MOTHER_MARKING_ODDS: i32 = 2;
const FATHER_MARKING_ODDS: i32 = 4;
const MARKING_ODDS: i32 = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foal {
    pub breed: Breed,
    pub variant: Option<i32>,
    pub stats: Option<[f64; 3]>,
    pub strength: Option<i32>,
}

pub struct Parent<'a> {
    pub breed: Breed,
    pub data: &'a SynchedData,
    pub attributes: &'a Attributes,
}

fn pick(random: &mut LegacyRandom, odds: [i32; 3], [mother, father]: [i32; 2], count: i32) -> i32 {
    let select = random.next_int_bounded(odds[2]);
    if select < odds[0] {
        mother
    } else if select < odds[1] {
        father
    } else {
        random.next_int_bounded(count)
    }
}

fn coat_draw(random: &mut LegacyRandom, mother: &SynchedData, father: &SynchedData) -> i32 {
    let coats = [coat(mother), coat(father)];
    let chosen = pick(
        random,
        [MOTHER_COAT_ODDS, FATHER_COAT_ODDS, COAT_ODDS],
        coats,
        COATS.len() as i32,
    );
    let marks = [markings(mother), markings(father)];
    let marked = pick(
        random,
        [MOTHER_MARKING_ODDS, FATHER_MARKING_ODDS, MARKING_ODDS],
        marks,
        MARKINGS,
    );
    variant_and_markings(chosen, marked)
}

pub fn draw_foal(random: &mut LegacyRandom, mother: &Parent, father: &Entity) -> Option<Foal> {
    let father_breed = equine(father)?.breed;
    let breed = mother.breed.foal_with(father_breed)?;
    let mut variant = (breed == Breed::Horse).then(|| coat_draw(random, mother.data, &father.data));
    let father_attributes = &state(father)?.living.attributes;
    let stats = mother.breed.mixes_stats().then(|| {
        OFFSPRING_STATS.map(|attribute| {
            offspring_stat(
                attribute,
                (
                    mother.attributes.base(attribute),
                    father_attributes.base(attribute),
                ),
                random,
            )
        })
    });
    let mut strength = None;
    if breed.llama() {
        strength = Some(super::llama::offspring_strength(
            random,
            [
                super::llama::strength(mother.data),
                super::llama::strength(&father.data),
            ],
        ));
        variant = Some(if random.next_boolean() {
            super::llama::variant(mother.data)
        } else {
            super::llama::variant(&father.data)
        });
    }
    Some(Foal {
        breed,
        variant,
        stats,
        strength,
    })
}

pub fn pass_on(child: &mut Entity, inherit: Inherit) {
    let Inherit::Foal(foal) = inherit else {
        return;
    };
    if let Some(strength) = foal.strength {
        super::llama::set_strength(&mut child.data, strength);
    }
    match foal.variant {
        Some(variant) if foal.breed.llama() => super::llama::set_variant(&mut child.data, variant),
        Some(variant) => child
            .data
            .set(HORSE_DATA_ID_TYPE_VARIANT, EntityValue::Int(variant)),
        None => {}
    }
    if foal.breed == Breed::TraderLlama {
        mob_mut(&mut child.behavior).persistence_required = true;
    }
    let Some(stats) = foal.stats else {
        return;
    };
    let attributes = &mut mob_mut(&mut child.behavior).living.attributes;
    for (attribute, value) in OFFSPRING_STATS.into_iter().zip(stats) {
        attributes.set_base(attribute, value);
    }
}
