use calcite_random::RandomSource;

use super::super::spawn::{SpawnGroup, finalize_mob};
use super::super::{MobKind, mob_mut, state};
use super::Aquatic;
use super::fish::FishKind;
use super::fish_variants::{draw_salmon_size, draw_tropical_variant};
use crate::game::entities::entity::Entity;

fn kind_of(entity: &Entity) -> Option<FishKind> {
    match &state(entity)?.kind {
        MobKind::Aquatic(Aquatic::Fish(fish)) => Some(fish.kind),
        _ => None,
    }
}

pub fn finalize_fish(
    entity: &mut Entity,
    random: &mut impl RandomSource,
    group: &mut Option<SpawnGroup>,
) -> bool {
    let Some(kind) = kind_of(entity) else {
        return false;
    };
    if kind == FishKind::Salmon {
        let Entity {
            data, random: own, ..
        } = entity;
        draw_salmon_size(data, own);
    }
    finalize_mob(entity, random);
    if kind == FishKind::Pufferfish {
        return true;
    }
    let grouped = match group {
        Some(SpawnGroup::School { variant, leader }) => Some((*variant, *leader)),
        _ => None,
    };
    let id = entity.id;
    let Entity { data, behavior, .. } = entity;
    let MobKind::Aquatic(Aquatic::Fish(fish)) = &mut mob_mut(behavior).kind else {
        return true;
    };
    match grouped {
        Some((_, leader)) => fish.leader = Some(leader),
        None => {
            *group = Some(SpawnGroup::School {
                variant: None,
                leader: id,
            })
        }
    }
    if kind != FishKind::TropicalFish {
        return true;
    }
    let known = grouped.and_then(|(variant, _)| variant);
    let drawn = draw_tropical_variant(fish, data, known, random);
    if let (None, Some(variant)) = (known, drawn) {
        *group = Some(SpawnGroup::School {
            variant: Some(variant),
            leader: id,
        });
    }
    true
}

pub fn add_follower(leader: &mut Entity) {
    if let MobKind::Aquatic(Aquatic::Fish(fish)) = &mut mob_mut(&mut leader.behavior).kind {
        fish.school_size += 1;
    }
}
