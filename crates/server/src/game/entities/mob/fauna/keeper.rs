use calcite_ai::{Owner, PlayerGlimpse};
use calcite_data::damage_tags::NO_WOLF_RETALIATION;
use calcite_data::damage_types;

use super::super::state;
use super::super::view::entity_glimpse;
use super::pet;
use crate::game::entities::Entities;
use crate::game::entities::data::SynchedData;

const RETALIATION_TICKS: i64 = 100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keeper {
    pub id: i32,
    pub uuid: u128,
    pub last_damage: Option<(usize, i64)>,
    pub hurt_by: Option<u128>,
    pub hurt_by_time: i32,
    pub hurt: Option<i32>,
    pub hurt_time: i32,
    pub sleeping: bool,
    pub sleep_timer: i32,
    pub perch: Perch,
    pub piglin_safe_armor: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Perch {
    pub flying: bool,
    pub in_water: bool,
    pub in_powder_snow: bool,
    pub takes_rider: bool,
}

pub fn retaliates(last_damage: Option<(usize, i64)>, game_time: i64) -> bool {
    last_damage.is_some_and(|(kind, time)| {
        game_time - time <= RETALIATION_TICKS && !damage_types()[kind].is(NO_WOLF_RETALIATION)
    })
}

fn id_of(uuid: u128, keepers: &[Keeper], store: &Entities) -> Option<i32> {
    keepers
        .iter()
        .find(|keeper| keeper.uuid == uuid)
        .map(|keeper| keeper.id)
        .or_else(|| store.entity_with_uuid(uuid))
}

pub struct Sight<'a> {
    pub keepers: &'a [Keeper],
    pub players: &'a [PlayerGlimpse],
    pub strays: &'a [PlayerGlimpse],
    pub store: &'a Entities,
    pub game_time: i64,
}

fn player_owner(keeper: &Keeper, sight: &Sight) -> Option<Owner> {
    let player = sight
        .players
        .iter()
        .find(|player| player.glimpse.id == keeper.id)?;
    Some(Owner {
        glimpse: player.glimpse,
        same_level: true,
        spectator: player.spectator,
        retaliates: retaliates(keeper.last_damage, sight.game_time),
        hurt_by: keeper
            .hurt_by
            .and_then(|uuid| id_of(uuid, sight.keepers, sight.store)),
        hurt_by_time: keeper.hurt_by_time,
        hurt: keeper.hurt,
        hurt_time: keeper.hurt_time,
    })
}

fn mob_owner(uuid: u128, sight: &Sight) -> Option<Owner> {
    let entity = sight.store.get(sight.store.entity_with_uuid(uuid)?)?;
    let mob = state(entity)?;
    let hurt_by = mob.combat.hurt_by_mob;
    Some(Owner {
        glimpse: entity_glimpse(entity),
        same_level: true,
        spectator: false,
        retaliates: retaliates(mob.combat.last_damage, sight.game_time),
        hurt_by: hurt_by.and_then(|hurt_by| {
            hurt_by
                .id
                .or_else(|| id_of(hurt_by.uuid, sight.keepers, sight.store))
        }),
        hurt_by_time: hurt_by.map_or(0, |hurt_by| hurt_by.time),
        hurt: mob.combat.hurt_mob.map(|(id, _)| id),
        hurt_time: mob.combat.hurt_mob.map_or(0, |(_, stamp)| stamp),
    })
}

pub fn owner_of(data: &SynchedData, sight: &Sight) -> Option<Owner> {
    resolve(pet::owner(data)?, sight)
}

pub fn resolve(uuid: u128, sight: &Sight) -> Option<Owner> {
    match sight.keepers.iter().find(|keeper| keeper.uuid == uuid) {
        Some(keeper) => player_owner(keeper, sight),
        None => mob_owner(uuid, sight).or_else(|| stray_owner(uuid, sight)),
    }
}

fn stray_owner(uuid: u128, sight: &Sight) -> Option<Owner> {
    let stray = sight.strays.iter().find(|stray| stray.uuid == uuid)?;
    Some(Owner {
        glimpse: stray.glimpse,
        same_level: false,
        spectator: stray.spectator,
        retaliates: false,
        hurt_by: None,
        hurt_by_time: 0,
        hurt: None,
        hurt_time: 0,
    })
}
