use super::Game;
use super::entities::Effect;
use super::entities::mob::{
    happy_ghast_passengers_changed, happy_ghast_player_above, is_happy_ghast,
};

impl Game {
    pub(in crate::game) fn ghast_riders_changed(
        &mut self,
        level: usize,
        vehicle: i32,
        boarder: Option<i32>,
    ) {
        self.tell_ghast(level, vehicle, boarder, true);
    }

    pub(in crate::game) fn ghast_rider_left_sounded(&mut self, level: usize, vehicle: i32) {
        self.tell_ghast(level, vehicle, None, false);
    }

    fn tell_ghast(&mut self, level: usize, vehicle: i32, boarder: Option<i32>, sounds: bool) {
        let Some(carrier) = self.entities[level]
            .get(vehicle)
            .filter(|carrier| is_happy_ghast(carrier))
        else {
            return;
        };
        let glimpses: Vec<_> = self
            .player_glimpses(level)
            .into_iter()
            .filter(|player| Some(player.glimpse.id) != boarder)
            .collect();
        let above = happy_ghast_player_above(carrier, &self.entities[level], &glimpses);
        let Some(carrier) = self.entities[level].get_mut(vehicle) else {
            return;
        };
        let mut effects = Vec::new();
        happy_ghast_passengers_changed(carrier, above, &mut effects);
        effects.retain(|effect| sounds || !matches!(effect, Effect::Sound(..)));
        let position = carrier.body.position;
        self.apply_entity_effects(level, vehicle, position, effects);
    }
}
