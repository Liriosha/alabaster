use calcite_data::entity_types;
use calcite_random::{LegacyRandom, RandomSource};

use super::super::sheep::mixed_dye;
use super::super::spawn::{Circumstances, SpawnGroup, finalize_mob, select_variant};
use super::super::variants::pick_random;
use super::super::{MobKind, mob_mut, state};
use super::pet::{self, set_owner};
use super::{Fauna, cat, ocelot, parrot, polar_bear, wolf};
use crate::game::entities::entity::Entity;

const BABY_START_AGE: i32 = -24000;
const BABY_CHANCE: f32 = 0.05;

pub fn breed_sound(kind: usize, random: &mut LegacyRandom) -> Option<&'static str> {
    match entity_types()[kind].name {
        wolf::WOLF => pick_random(wolf::VARIANTS.sound_registry, random),
        _ => None,
    }
}

pub fn finalize(
    entity: &mut Entity,
    spawn: &Circumstances,
    random: &mut impl RandomSource,
    group: &mut Option<SpawnGroup>,
) {
    let block = entity.body.block_position();
    match &mut mob_mut(&mut entity.behavior).kind {
        MobKind::Fauna(Fauna::Wolf(_)) => return finalize_wolf(entity, spawn, random, group),
        MobKind::Fauna(Fauna::Cat(_)) => return finalize_cat(entity, spawn, random, group),
        MobKind::Fauna(Fauna::Fox(_)) => {
            return super::fox_life::finalize(entity, spawn, random, group);
        }
        MobKind::Fauna(Fauna::Panda(_)) => {
            super::panda_life::finalize(entity, spawn, random, group)
        }
        MobKind::Fauna(Fauna::Ocelot(_)) => {
            group.get_or_insert(SpawnGroup::Ageable {
                size: 0,
                babies: true,
                baby_chance: ocelot::BABY_CHANCE,
            });
        }
        MobKind::Fauna(Fauna::PolarBear(_)) => {
            group.get_or_insert(SpawnGroup::Ageable {
                size: 0,
                babies: true,
                baby_chance: polar_bear::BABY_CHANCE,
            });
        }
        MobKind::Fauna(Fauna::Parrot(_)) => {
            parrot::pick_variant(&mut entity.data, random);
            group.get_or_insert(SpawnGroup::Ageable {
                size: 0,
                babies: false,
                baby_chance: BABY_CHANCE,
            });
        }
        MobKind::Fauna(Fauna::Turtle(turtle)) => turtle.state.home = block,
        _ => {}
    }
    age_in_group(entity, random, group);
    finalize_mob(entity, random);
}

fn finalize_cat(
    entity: &mut Entity,
    spawn: &Circumstances,
    random: &mut impl RandomSource,
    group: &mut Option<SpawnGroup>,
) {
    age_in_group(entity, random, group);
    finalize_mob(entity, random);
    let variants = &cat::VARIANTS;
    if let Some(variant) = select_variant(variants.variant_registry, &spawn.context(), random) {
        variants.set_variant(&mut entity.data, variant);
    }
    if let Some(sound) = pick_random(variants.sound_registry, random) {
        variants.set_sound(&mut entity.data, sound);
    }
}

fn finalize_wolf(
    entity: &mut Entity,
    spawn: &Circumstances,
    random: &mut impl RandomSource,
    group: &mut Option<SpawnGroup>,
) {
    let variants = &wolf::VARIANTS;
    match group {
        Some(SpawnGroup::Pack { variant, .. }) => variants.set_variant(&mut entity.data, variant),
        _ => {
            if let Some(variant) =
                select_variant(variants.variant_registry, &spawn.context(), random)
            {
                variants.set_variant(&mut entity.data, variant);
                *group = Some(SpawnGroup::Pack { variant, size: 0 });
            }
        }
    }
    if let Some(sound) = pick_random(variants.sound_registry, random) {
        variants.set_sound(&mut entity.data, sound);
    }
    age_in_group(entity, random, group);
    finalize_mob(entity, random);
}

fn age_in_group(
    entity: &mut Entity,
    random: &mut impl RandomSource,
    group: &mut Option<SpawnGroup>,
) {
    let Some(ageable) = mob_mut(&mut entity.behavior).kind.ageable_mut() else {
        return;
    };
    match group.get_or_insert(SpawnGroup::Ageable {
        size: 0,
        babies: true,
        baby_chance: BABY_CHANCE,
    }) {
        SpawnGroup::Pack { size, .. } => *size += 1,
        SpawnGroup::Ageable {
            size,
            babies,
            baby_chance,
        } => {
            if *babies && *size > 0 && random.next_float() <= *baby_chance {
                ageable.set_age(&mut entity.data, BABY_START_AGE);
            }
            *size += 1;
        }
        SpawnGroup::Zombie { .. }
        | SpawnGroup::Spider { .. }
        | SpawnGroup::School { .. }
        | SpawnGroup::Herd { .. }
        | SpawnGroup::Llamas { .. }
        | SpawnGroup::Rabbits { .. }
        | SpawnGroup::Axolotl { .. } => {}
    }
}

pub fn pass_on(
    child: &mut Entity,
    mother: &Entity,
    father: &Entity,
    sound: Option<&'static str>,
    random: &mut LegacyRandom,
) {
    match state(child).map(|mob| &mob.kind) {
        Some(MobKind::Fauna(Fauna::Wolf(_))) => pass_on_wolf(child, mother, father, sound, random),
        Some(MobKind::Fauna(Fauna::Cat(_))) => pass_on_cat(child, mother, father, random),
        _ => {}
    }
}

fn pass_on_cat(child: &mut Entity, mother: &Entity, father: &Entity, random: &mut LegacyRandom) {
    if !pet::is_tame(&mother.data) {
        return;
    }
    set_owner(&mut child.data, pet::owner(&mother.data));
    cat::set_tame(child, true);
    let (first, second) = (
        cat::collar_color(&mother.data) as usize,
        cat::collar_color(&father.data) as usize,
    );
    cat::set_collar_color(&mut child.data, mixed_dye(first, second, random) as i32);
}

fn pass_on_wolf(
    child: &mut Entity,
    mother: &Entity,
    father: &Entity,
    sound: Option<&'static str>,
    random: &mut LegacyRandom,
) {
    if pet::is_tame(&mother.data) {
        set_owner(&mut child.data, pet::owner(&mother.data));
        wolf::set_tame(
            &mut child.data,
            &mut mob_mut(&mut child.behavior).living,
            true,
        );
        let (first, second) = (
            wolf::collar_color(&mother.data) as usize,
            wolf::collar_color(&father.data) as usize,
        );
        wolf::set_collar_color(&mut child.data, mixed_dye(first, second, random) as i32);
    }
    if let Some(sound) = sound {
        wolf::VARIANTS.set_sound(&mut child.data, sound);
    }
}
