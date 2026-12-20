use calcite_items::ItemStack;

use super::commands::Target;
use super::entities::{Behavior, Entity, cloud_owner, mob, resize_cloud};
use super::play::{Arena, Scores};
use super::{Game, Listener};
use crate::messages::ConnectionId;
use crate::physics::Aabb;

const REACH: f64 = 2.0;
const BOTTLED: f32 = -0.5;

impl Game {
    pub(super) fn dragon_breath_near(&self, level: usize, player: Aabb) -> Option<i32> {
        let store = &self.entities[level];
        let dragon_owned = |entity: &Entity| {
            cloud_owner(entity)
                .and_then(|owner| store.entity_with_uuid(owner))
                .and_then(|id| store.get(id))
                .is_some_and(mob::dragon::is_dragon)
        };
        store
            .search(&player.inflate([REACH; 3]))
            .into_iter()
            .find(|id| {
                store.get(*id).is_some_and(|entity| {
                    !entity.removed
                        && matches!(entity.behavior, Behavior::Cloud(_))
                        && dragon_owned(entity)
                })
            })
    }

    pub(super) fn bottle_breath(&mut self, origin: ConnectionId, cloud: i32, used: &ItemStack) {
        let Some(level) = self.player(origin).map(|player| player.level_index()) else {
            return;
        };
        if let Some(entity) = self.entities[level].get_mut(cloud) {
            resize_cloud(entity, BOTTLED);
        }
        let facts = self.loot_facts(Target::Entity(level, cloud));
        let mut others = Vec::new();
        if let Some(peer) = self.peers.get_mut(&origin)
            && let Listener::Play(player) = &mut peer.listener
            && let Some(facts) = facts
        {
            let mut scores = Scores {
                board: &mut self.scoreboard,
                to_others: &mut others,
            };
            let mut arena = Arena {
                commands: &peer.commands,
                shared: &self.shared,
                scores: &mut scores,
            };
            player.trigger_interacted_with_entity(used, facts, &mut arena);
        }
        self.broadcast_from(origin, &others);
    }
}
