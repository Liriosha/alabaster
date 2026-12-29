use calcite_loot::EntityFacts;

use super::data::SILENT;
use super::mob::Place;
use super::mob::zombie_villager::{
    self as zombie_villager, CURE_FINISH_EVENT, ZOMBIE_VILLAGER, ZOMBIFY_EVENT,
};
use super::mob::{self, NoHost, SpawnGroup, SpawnReason, VILLAGER};
use super::tick::Effect;
use crate::game::play::{Arena, DamageSource, Scores};
use crate::game::{Game, Listener};

impl Game {
    pub(super) fn zombify_villager(
        &mut self,
        level: usize,
        id: i32,
        position: [f64; 3],
        killer: u128,
        source: &DamageSource,
    ) -> bool {
        let difficulty = self.shared.world.difficulty;
        let killer = self.entities[level].entity_with_uuid(killer);
        let perishes = match killer.and_then(|killer| self.entities[level].get_mut(killer)) {
            Some(killer) => zombie_villager::villager_perishes(killer, difficulty),
            None => true,
        };
        let mark = killer
            .and_then(|killer| self.entities[level].get(killer))
            .map(|killer| (killer.data.boolean(SILENT), killer.body.block_position()));
        if perishes {
            return self.perish_villager(level, id, position, source);
        }
        self.ensure_villager_offers(level, id);
        let Some(mut converting) = self.begin_conversion(level, id, ZOMBIE_VILLAGER, true) else {
            return self.perish_villager(level, id, position, source);
        };
        let mut after = std::mem::take(&mut converting.after);
        let zombie = &mut converting.to;
        if let Some(villager) = self.entities[level].get(id) {
            zombie_villager::carry_finalized(zombie, villager);
        }
        let group = Some(SpawnGroup::Zombie {
            baby: false,
            jockey: true,
        });
        mob::finalize_spawn_grouped(
            zombie,
            (&mut self.shared.world, level),
            SpawnReason::Conversion,
            group,
            &mut NoHost,
        );
        if let Some(villager) = self.entities[level].get(id) {
            zombie_villager::carry_villager(zombie, villager);
        }
        if let Some((false, block)) = mark {
            after.push(Effect::LevelEvent(ZOMBIFY_EVENT, block, 0));
        }
        self.apply_entity_effects(level, id, position, after);
        self.end_conversion(level, id, converting);
        true
    }

    fn perish_villager(
        &mut self,
        level: usize,
        id: i32,
        position: [f64; 3],
        source: &DamageSource,
    ) -> bool {
        let mut effects = Vec::new();
        let place = Place {
            world: &self.shared.world,
            level,
            store: None,
        };
        if let Some(victim) = self.entities[level].get_mut(id) {
            mob::perish(victim, source, &place, &mut effects);
        }
        self.apply_entity_effects(level, id, position, effects)
    }

    pub(super) fn cure_zombie_villager(
        &mut self,
        level: usize,
        id: i32,
        position: [f64; 3],
    ) -> bool {
        let Some(mut converting) = self.begin_conversion(level, id, VILLAGER, false) else {
            return false;
        };
        let mut after = std::mem::take(&mut converting.after);
        let villager = &mut converting.to;
        let Some(zombie) = self.entities[level].get_mut(id) else {
            return false;
        };
        zombie_villager::drop_preserved_equipment(zombie, villager, &mut after);
        zombie_villager::cure_into(zombie, villager);
        let starter = zombie_villager::starter(zombie);
        let silent = zombie.data.boolean(SILENT);
        let block = zombie.body.block_position();
        let zombie_facts = mob::loot_facts(zombie, &self.shared.world.levels[level]);
        mob::finalize_spawn(
            villager,
            &mut self.shared.world,
            level,
            SpawnReason::Conversion,
            &mut NoHost,
        );
        zombie_villager::remake_villager_brain(villager);
        if let Some(curer) = starter.filter(|curer| {
            self.in_game()
                .any(|(_, player)| player.level_index() == level && player.profile.id == *curer)
        }) {
            self.trigger_cured_zombie_villager(
                curer,
                zombie_facts,
                mob::loot_facts(villager, &self.shared.world.levels[level]),
            );
            zombie_villager::reward_curer(villager, curer);
        }
        zombie_villager::nauseate(villager, &mut after);
        if !silent {
            after.push(Effect::LevelEvent(CURE_FINISH_EVENT, block, 0));
        }
        self.apply_entity_effects(level, id, position, after);
        self.end_conversion(level, id, converting);
        true
    }

    fn trigger_cured_zombie_villager(
        &mut self,
        curer: u128,
        zombie: EntityFacts,
        villager: EntityFacts,
    ) {
        let Some(origin) = self.player_by_profile(curer) else {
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
            player.trigger_cured_zombie_villager(zombie, &villager, &mut arena);
        }
        self.flush_signals(origin);
        self.broadcast_from(origin, &others);
    }
}
