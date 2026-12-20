use calcite_ai::PlayerGlimpse;
use calcite_random::LegacyRandom;

use super::mob::{self, MobCtx};
use crate::game::Game;

impl Game {
    pub(in crate::game) fn recompute_every_reshaped_path(&mut self) {
        if !self.shared.world.follow_ups.take_reshaped() {
            return;
        }
        for level in 0..self.shared.world.levels.len() {
            if self.shared.world.levels[level].has_reshaped() {
                self.recompute_reshaped_paths(level);
            }
        }
    }

    pub(in crate::game) fn recompute_reshaped_paths(&mut self, level: usize) {
        let reshaping = self.shared.world.levels[level].take_reshaped();
        let mut walking: Option<Vec<i32>> = None;
        for entry in reshaping.pending() {
            let pos = entry.pos;
            let store = &self.entities[level];
            let candidates = walking.get_or_insert_with(|| {
                store
                    .all()
                    .filter(|entity| {
                        mob::state(entity).is_some_and(|mob| mob.navigation.path.has_open_path())
                    })
                    .map(|entity| entity.id)
                    .collect()
            });
            let due: Vec<i32> = candidates
                .iter()
                .filter_map(|&id| store.get(id))
                .filter(|entity| {
                    mob::state(entity).is_some_and(|mob| {
                        mob.navigation
                            .path
                            .should_recompute_path_from(entity.body.position, pos)
                    })
                })
                .map(|entity| entity.id)
                .collect();
            if due.is_empty() {
                continue;
            }
            walking = None;
            let place = &mut self.shared.world.levels[level];
            for [x, y, z] in reshaping.sent_after(entry) {
                place.path_types.get_mut().invalidate(x, y, z);
            }
            place.rewound = reshaping.rewound(entry, place.game_time());
            for id in due {
                self.think_now(level, id, |ctx| ctx.recompute_path());
            }
            let place = &mut self.shared.world.levels[level];
            place.rewound = None;
            for [x, y, z] in reshaping.sent_after(entry) {
                place.path_types.get_mut().invalidate(x, y, z);
            }
        }
    }

    pub(in crate::game) fn valid_mob_target(&mut self, level: usize, id: i32) -> Option<i32> {
        let raw = self.entities[level].get(id).and_then(mob::get_target)?;
        let away = self
            .in_game()
            .find(|(_, player)| player.entity_id() == raw && player.level_index() != level);
        let away = away.map(|(_, player)| self.player_glimpse(player));
        let mut target = None;
        self.think_seeing(level, id, away, |ctx| target = ctx.valid_own_target());
        target
    }

    pub(in crate::game) fn think_now(
        &mut self,
        level: usize,
        id: i32,
        act: impl FnOnce(&mut MobCtx<'_>),
    ) {
        self.think_seeing(level, id, None, act);
    }

    fn think_seeing(
        &mut self,
        level: usize,
        id: i32,
        away: Option<PlayerGlimpse>,
        act: impl FnOnce(&mut MobCtx<'_>),
    ) {
        if !self.entities[level]
            .get(id)
            .is_some_and(|entity| mob::state(entity).is_some())
        {
            return;
        }
        let mut glimpses = self.player_glimpses(level);
        glimpses.extend(away);
        let keepers = self.player_keepers(level);
        let strays = self.player_strays(level);
        let Some(mut entity) = self.entities[level].take(id) else {
            return;
        };
        let mut effects = Vec::new();
        let Game {
            entities, shared, ..
        } = self;
        let world = &mut shared.world;
        let mut level_random =
            std::mem::replace(&mut *world.levels[level].random, LegacyRandom::new(0));
        mob::think_with(
            &mut entity,
            &entities[level],
            (world, level),
            (&glimpses, &keepers, &strays),
            &mut level_random,
            &mut effects,
            |_, ctx| act(ctx),
        );
        *world.levels[level].random = level_random;
        let position = entity.body.position;
        self.entities[level].restore(entity);
        self.apply_entity_effects(level, id, position, effects);
    }
}
