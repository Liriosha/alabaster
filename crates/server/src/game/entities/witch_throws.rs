use calcite_data::effect_ids::{POISON, SLOWNESS, WEAKNESS};

use super::mob::{self, PotionThrow, health};
use crate::game::Game;

impl Game {
    pub(in crate::game) fn witch_throw(&mut self, level: usize, witch: i32, target: i32) {
        let Some(aim) = self.potion_target(level, target) else {
            return;
        };
        let thrown = self.affect_mob(level, witch, |entity, _, _| {
            let mut after = Vec::new();
            let lob = mob::throw_potion(entity, &aim, &mut after);
            (lob, after)
        });
        let Some((Some(lob), after)) = thrown else {
            return;
        };
        self.mob_lob(level, witch, &lob);
        let position = self.entities[level]
            .get(witch)
            .map_or([0.0; 3], |entity| entity.body.position);
        self.apply_entity_effects(level, witch, position, after);
    }

    fn potion_target(&self, level: usize, target: i32) -> Option<PotionThrow> {
        if let Some(connection) = self.entities[level].player_connection(target) {
            let player = self.player(connection)?;
            let position = player.position();
            return Some(PotionThrow {
                position,
                delta: player.body().delta,
                eye_y: position[1] + player.eye_height(&self.shared),
                health: player.health(),
                raider: false,
                slowed: player.has_effect(SLOWNESS),
                poisoned: player.has_effect(POISON),
                weakened: player.has_effect(WEAKNESS),
            });
        }
        let entity = self.entities[level].get(target)?;
        let state = mob::state(entity)?;
        let has = |effect: usize| state.living.effects.has(effect);
        Some(PotionThrow {
            position: entity.body.position,
            delta: entity.body.delta,
            eye_y: entity.body.position[1] + f64::from(entity.size().eye_height),
            health: health(&entity.data),
            raider: mob::is_raider(entity),
            slowed: has(SLOWNESS),
            poisoned: has(POISON),
            weakened: has(WEAKNESS),
        })
    }
}
