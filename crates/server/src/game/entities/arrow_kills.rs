use calcite_items::ItemStack;

use super::{Behavior, Member, arrow, mob};
use crate::game::Game;
use crate::game::commands::Target;

impl Game {
    pub(super) fn award_arrow_kills(
        &mut self,
        level: usize,
        id: i32,
        target: Member,
        (owner, weapon): (Option<u128>, Option<&ItemStack>),
    ) {
        let dead = match target {
            Member::Player(connection) => match self.player(connection) {
                Some(player) => !player.is_alive(),
                None => return,
            },
            Member::Entity(victim) => match self.entities[level].get(victim) {
                Some(entity) if matches!(entity.behavior, Behavior::Mob(_)) => {
                    entity.removed || mob::health(&entity.data) <= 0.0
                }
                _ => return,
            },
        };
        let Some(entity) = self.entities[level].get_mut(id) else {
            return;
        };
        let victims = if arrow::pierce_level(&entity.data) > 0 {
            let killed = &mut arrow::state(entity).pierced_and_killed;
            if dead {
                killed.push(target);
            }
            killed.clone()
        } else if dead {
            vec![target]
        } else {
            return;
        };
        let Some(shooter) = owner.and_then(|owner| self.player_by_profile(owner)) else {
            return;
        };
        let victims: Vec<calcite_loot::EntityFacts> = victims
            .into_iter()
            .filter_map(|victim| self.loot_facts(Target::of(level, victim)))
            .collect();
        self.player_suffers(shooter, |player, arena| {
            player.trigger_killed_by_arrow(&victims, weapon, arena)
        });
    }
}
