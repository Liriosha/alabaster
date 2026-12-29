use calcite_data::entity_is;
use calcite_java::uuid::uuid_to_string;

use super::entity::{Behavior, Entity};
use super::{Entities, mob};
use crate::game::Game;
use crate::game::scoreboard::Team;
use crate::world::loot_world::ScoreMirror;

const TAMABLE: &str = "TamableAnimal";

pub enum Bond {
    Root(String),
    Owned(Option<u128>),
}

pub fn bond(entity: &Entity) -> Option<Bond> {
    if entity.removed || !matches!(entity.behavior, Behavior::Mob(_)) {
        return None;
    }
    if entity_is(entity.kind, TAMABLE) {
        return Some(Bond::Owned(mob::pet_owner(&entity.data)));
    }
    if let Some(equine) = mob::equine::equine(entity) {
        return Some(Bond::Owned(equine.steed.owner));
    }
    if mob::is_vex(entity) {
        return Some(Bond::Owned(mob::vex_owner(entity)));
    }
    Some(Bond::Root(uuid_to_string(entity.uuid)))
}

fn root_owner(pet: u128, owner: u128, find: &dyn Fn(u128) -> Option<Bond>) -> Option<String> {
    let mut seen = vec![pet];
    let mut current = owner;
    loop {
        match find(current)? {
            Bond::Root(holder) => return Some(holder),
            Bond::Owned(next) => {
                let next = next?;
                if seen.contains(&next) {
                    return None;
                }
                seen.push(current);
                current = next;
            }
        }
    }
}

pub fn tame_owner(entity: &Entity) -> Option<u128> {
    (entity_is(entity.kind, TAMABLE) && mob::is_tame(&entity.data))
        .then(|| mob::pet_owner(&entity.data))
        .flatten()
}

fn team_with_owner<T>(
    uuid: u128,
    tame_owner: Option<u128>,
    team_of: impl Fn(&str) -> Option<T>,
    find: &dyn Fn(u128) -> Option<Bond>,
) -> Option<T> {
    if let Some(team) = team_of(&uuid_to_string(uuid)) {
        return Some(team);
    }
    team_of(&root_owner(uuid, tame_owner?, find)?)
}

pub fn mirrored_team_of(
    uuid: u128,
    tame_owner: Option<u128>,
    store: &Entities,
    teams: &ScoreMirror,
) -> Option<String> {
    let find = |owner: u128| {
        teams
            .online_name(owner)
            .map(Bond::Root)
            .or_else(|| store.get(store.entity_with_uuid(owner)?).and_then(bond))
    };
    team_with_owner(uuid, tame_owner, |holder| teams.team(holder), &find)
}

pub fn mirrored_team(entity: &Entity, store: &Entities, teams: &ScoreMirror) -> Option<String> {
    mirrored_team_of(entity.uuid, tame_owner(entity), store, teams)
}

impl Game {
    pub(in crate::game) fn entity_team(&self, entity: &Entity) -> Option<&Team> {
        if self.scoreboard.team_count() == 0 {
            return None;
        }
        team_with_owner(
            entity.uuid,
            tame_owner(entity),
            |holder| self.scoreboard.team_of(holder),
            &|uuid| self.bond_in_any_level(uuid),
        )
    }

    fn bond_in_any_level(&self, uuid: u128) -> Option<Bond> {
        if let Some((_, player)) = self.in_game().find(|(_, player)| player.profile.id == uuid) {
            return (!player.is_removed()).then(|| Bond::Root(player.profile.name.clone()));
        }
        self.entities
            .iter()
            .find_map(|store| store.get(store.entity_with_uuid(uuid)?).and_then(bond))
    }
}
