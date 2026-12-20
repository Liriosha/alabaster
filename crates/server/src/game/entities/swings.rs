use super::entity::Behavior;
use super::mob;
use crate::game::Game;
use crate::game::play::SwingAnimation;

impl Game {
    pub(in crate::game) fn swing_mob(
        &mut self,
        level: usize,
        id: i32,
        hand: i32,
        animation: SwingAnimation,
    ) -> bool {
        let Some(entity) = self.entities[level].get_mut(id) else {
            return false;
        };
        let position = entity.body.position;
        let Behavior::Mob(state) = &mut entity.behavior else {
            return false;
        };
        let effects: Vec<_> = mob::swing(&mut state.living, id, hand, animation)
            .into_iter()
            .collect();
        self.apply_entity_effects(level, id, position, effects);
        true
    }
}
