use calcite_items::ItemStack;

use super::commands::Target;
use super::entities::Behavior;
use super::play::{Arena, Scores};
use super::{ConnectionId, Game, Listener};

impl Game {
    pub(super) fn thrown_pickup_by_player(
        &mut self,
        id: ConnectionId,
        stack: &ItemStack,
        thrower: u128,
    ) {
        if let Some(origin) = self.player_by_profile(thrower)
            && let Some(collector) = self.loot_facts(Target::Player(id))
        {
            self.player_suffers(origin, |player, arena| {
                player.trigger_thrown_item_picked_up_by_entity(stack, collector, arena)
            });
        }
        let Some(thrower) = self
            .target_by_uuid(thrower)
            .and_then(|thrower| self.loot_facts(thrower))
        else {
            return;
        };
        self.player_suffers(id, |player, arena| {
            player.trigger_thrown_item_picked_up(stack, &thrower, arena)
        });
    }

    pub(super) fn trigger_thrown_pickup(&mut self, level: usize, item: i32, collector: i32) {
        let Some((thrower, picked)) =
            self.entities[level]
                .get(item)
                .and_then(|entity| match &entity.behavior {
                    Behavior::Item(state) => {
                        state.thrower.map(|thrower| (thrower, state.stack.clone()))
                    }
                    _ => None,
                })
        else {
            return;
        };
        let Some(origin) = self.player_by_profile(thrower) else {
            return;
        };
        let Some(entity) = self.loot_facts(Target::Entity(level, collector)) else {
            return;
        };
        let mut others = Vec::new();
        if let Some(peer) = self.peers.get_mut(&origin)
            && let Listener::Play(player) = &mut peer.listener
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
            player.trigger_thrown_item_picked_up_by_entity(&picked, entity, &mut arena);
        }
        self.flush_signals(origin);
        self.broadcast_from(origin, &others);
    }
}
