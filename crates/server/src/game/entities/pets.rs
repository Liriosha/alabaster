use calcite_nbt::Tag;

use super::mob;
use super::tick::Effect;
use crate::game::Game;
use crate::physics::Aabb;

impl Game {
    pub(super) fn refresh_anger_of_kin(&mut self, level: usize, id: i32, area: &Aabb) {
        let Some(kind) = self.entities[level].get(id).map(|entity| entity.kind) else {
            return;
        };
        let game_time = self.shared.world.levels[level].game_time();
        let kin: Vec<i32> = self.entities[level]
            .search(area)
            .into_iter()
            .filter(|&other| other != id)
            .collect();
        for other in kin {
            if let Some(entity) = self.entities[level].get_mut(other)
                && entity.kind == kind
                && !entity.removed
            {
                mob::forget_and_refresh_anger(entity, game_time);
            }
        }
    }

    pub(super) fn cat_hisses(&mut self, level: usize, cat: i32) {
        if let Some(Effect::Sound(sound, source)) =
            self.entities[level].get_mut(cat).and_then(mob::hiss)
        {
            self.play_footstep(level, &sound, source, None);
        }
    }

    pub(in crate::game) fn tell_owner(&self, owner: u128, message: &Tag) {
        let Some(connection) = self.player_by_profile(owner) else {
            return;
        };
        if self
            .player(connection)
            .is_some_and(|player| player.accepts_system_chat())
        {
            self.send_system_chat(connection, &crate::game::SystemChat::new(message, false));
        }
    }
}
