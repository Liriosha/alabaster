use calcite_data::effect_ids::HERO_OF_THE_VILLAGE;

use super::super::Game;
use super::super::play::EffectInstance;
use crate::world::raids::{HERO_DURATION, POST_RAID_TICK_LIMIT, Status};

const RAID_WIN: &str = "minecraft:raid_win";

impl Game {
    pub(super) fn count_down_to_victory(&mut self, level: usize, id: i32) {
        let won = self.with_raid(level, id, |raid, _| {
            if raid.post_raid_ticks < POST_RAID_TICK_LIMIT {
                raid.post_raid_ticks += 1;
                return None;
            }
            raid.status = Status::Victory;
            Some((
                raid.heroes.iter().map(|hero| hero.0).collect::<Vec<u128>>(),
                raid.omen_level,
            ))
        });
        let Some((heroes, omen_level)) = won else {
            return;
        };
        for hero in heroes {
            let Some(connection) = self.player_by_uuid(hero) else {
                continue;
            };
            if self
                .player(connection)
                .is_none_or(|player| player.level_index() != level || player.is_spectator())
            {
                continue;
            }
            let mut effect = EffectInstance::new(
                HERO_OF_THE_VILLAGE,
                HERO_DURATION,
                omen_level - 1,
                false,
                false,
            );
            effect.show_icon = true;
            let mut others = Vec::new();
            self.with_arena(connection, &mut others, |player, arena| {
                player.add_effect(effect, arena);
                player.award_custom_stat(RAID_WIN, arena.commands, arena.scores);
                player.trigger_hero_of_the_village(arena);
            });
            self.broadcast_from(connection, &others);
            self.flush_signals(connection);
        }
    }
}
