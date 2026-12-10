use calcite_random::LegacyRandom;

use super::enchanted_conditions::StruckVictim;
use super::entities::{Member, player_kind};
use super::play::DamageSource;
use super::{Game, Listener};

impl Game {
    pub(super) fn with_struck<R>(
        &mut self,
        level: usize,
        victim: Member,
        (source, reads): (&DamageSource, bool),
        run: impl FnOnce(&StruckVictim, &mut LegacyRandom) -> R,
    ) -> Option<R> {
        let Game {
            peers,
            entities,
            shared,
            ..
        } = self;
        let place = &shared.world.levels[level];
        match victim {
            Member::Player(connection) => {
                let peer = peers.get_mut(&connection)?;
                let Listener::Play(player) = &mut peer.listener else {
                    return None;
                };
                let struck = StruckVictim {
                    level: place,
                    source,
                    kind: player_kind(),
                    origin: player.position(),
                    facts: reads.then(|| player.loot_facts(shared)),
                };
                Some(run(&struck, player.random()))
            }
            Member::Entity(id) => {
                let store = &mut entities[level];
                let entity = if store.get(id).is_some() {
                    store.get_mut(id)
                } else {
                    store.limb_mut(id)
                }?;
                let struck = StruckVictim::of_entity(entity, place, source, reads);
                Some(run(&struck, &mut entity.random))
            }
        }
    }
}
