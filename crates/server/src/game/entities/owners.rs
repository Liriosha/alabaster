use super::{Behavior, Entities, Entity, mob};
use crate::game::Game;
use crate::game::play::Culprit;
use crate::game::play::PlayListener;
use crate::messages::ConnectionId;

pub(super) enum Owner {
    Player(ConnectionId),
    Living(usize, i32),
    Other,
    Gone,
}

impl Game {
    pub(super) fn projectile_owner(&self, level: usize, uuid: u128) -> Owner {
        if let Some((connection, _)) = self.in_game().find(|(_, player)| player.uuid() == uuid) {
            return Owner::Player(connection);
        }
        let others = (0..self.entities.len()).filter(|other| *other != level);
        std::iter::once(level)
            .chain(others)
            .find_map(|other| {
                let entities = &self.entities[other];
                let id = entities.entity_with_uuid(uuid)?;
                let entity = entities.get(id)?;
                Some(match entity.behavior {
                    Behavior::Mob(_) => Owner::Living(other, id),
                    _ => Owner::Other,
                })
            })
            .unwrap_or(Owner::Gone)
    }

    pub(super) fn resolve_kill_credit(&self, level: usize, entity: &mut Entity) {
        let Some(mob) = mob::state_mut(entity) else {
            return;
        };
        let unresolved = mob.combat.unresolved_memories();
        if unresolved.iter().all(Option::is_none) {
            return;
        }
        mob.combat.resolve_memories(
            unresolved.map(|uuid| uuid.and_then(|uuid| self.culprit_in_any_level(level, uuid))),
        );
    }

    pub(in crate::game) fn rebind_kill_credits(&mut self, uuid: u128) {
        let found = self
            .in_game()
            .find(|(_, player)| player.uuid() == uuid && !player.is_removed())
            .map(|(_, player)| {
                player
                    .culprit(&self.scoreboard)
                    .aimed(player.aim(&self.shared))
            });
        for store in &mut self.entities {
            let remembering: Vec<i32> = store
                .all()
                .filter(|entity| mob::state(entity).is_some_and(|mob| mob.combat.remembers(uuid)))
                .map(|entity| entity.id)
                .collect();
            for id in remembering {
                if let Some(mob) = store.get_mut(id).and_then(mob::state_mut) {
                    mob.combat.rebind(uuid, found.as_ref());
                }
            }
        }
    }

    pub(super) fn culprit_in_any_level(&self, level: usize, uuid: u128) -> Option<Culprit> {
        if let Some((_, player)) = self
            .in_game()
            .find(|(_, player)| player.uuid() == uuid && !player.is_removed())
        {
            return self.culprit_of(player.level_index(), uuid);
        }
        let others = (0..self.entities.len()).filter(|other| *other != level);
        std::iter::once(level)
            .chain(others)
            .find_map(|other| self.culprit_of(other, uuid))
    }
}

pub fn shot_owner_id<'a>(
    entities: &[Entities],
    mut players: impl Iterator<Item = &'a PlayListener>,
    shot: &Entity,
) -> Option<i32> {
    let owner = match &shot.behavior {
        Behavior::Projectile(projectile) => projectile.owner,
        Behavior::Arrow(arrow) => arrow.owner,
        _ => return None,
    };
    let Some(uuid) = owner else {
        return Some(0);
    };
    let player = players
        .find(|player| player.uuid() == uuid && !player.is_removed())
        .map(|player| player.entity_id());
    Some(
        player
            .or_else(|| {
                entities
                    .iter()
                    .find_map(|store| store.entity_with_uuid(uuid))
            })
            .unwrap_or(0),
    )
}

pub fn ownable_owner(entity: &Entity) -> Option<u128> {
    let state = mob::state(entity)?;
    if state.kind.pet().is_some() {
        return mob::pet_owner(&entity.data);
    }
    if let Some(equine) = mob::equine::equine(entity) {
        return equine.steed.owner;
    }
    mob::vex_owner(entity)
}

pub fn traceable_owner(entity: &Entity) -> Option<(u128, bool)> {
    match &entity.behavior {
        Behavior::Item(item) => item.thrower.map(|owner| (owner, false)),
        Behavior::Tnt(tnt) => tnt.owner().map(|owner| (owner, true)),
        Behavior::Cloud(cloud) => cloud.owner.map(|owner| (owner, true)),
        Behavior::Fangs(fangs) => fangs.owner.map(|owner| (owner, true)),
        Behavior::Mob(_) => mob::vex_owner(entity).map(|owner| (owner, true)),
        _ => super::vibrations::projectile_owner(entity).map(|owner| (owner, false)),
    }
}
