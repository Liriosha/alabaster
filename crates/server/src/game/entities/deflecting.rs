use super::projectile::{NewOwner, aim_deflect, redirectable};
use crate::game::Game;
use crate::game::play::body::view_vector;
use crate::messages::ConnectionId;

impl Game {
    fn look_of(&self, level: usize, uuid: u128) -> Option<([f64; 3], i32)> {
        if let Some((_, player)) = self
            .in_game()
            .find(|(_, player)| player.level_index() == level && player.uuid() == uuid)
        {
            let [y_rot, x_rot] = player.rotation();
            return Some((view_vector(x_rot, y_rot), player.entity_id()));
        }
        let id = self.entities[level].entity_with_uuid(uuid)?;
        let [y_rot, x_rot] = self.entities[level].get(id)?.body.rotation;
        Some((view_vector(x_rot, y_rot), id))
    }

    pub(in crate::game) fn redirect_projectile(
        &mut self,
        level: usize,
        target: i32,
        owner: Option<u128>,
    ) {
        let (look, id) = owner.and_then(|uuid| self.look_of(level, uuid)).unzip();
        if let Some(entity) = self.entities[level].get_mut(target) {
            aim_deflect(entity, look, NewOwner { uuid: owner, id });
        }
    }

    pub(in crate::game) fn momentum_deflect(
        &mut self,
        level: usize,
        target: i32,
        owner: Option<u128>,
        direction: [f64; 3],
    ) {
        let id = owner
            .and_then(|uuid| self.look_of(level, uuid))
            .map(|(_, id)| id);
        if let Some(entity) = self.entities[level].get_mut(target) {
            aim_deflect(entity, Some(direction), NewOwner { uuid: owner, id });
        }
    }

    pub(in crate::game) fn deflect_by_attack(&mut self, origin: ConnectionId, target: i32) -> bool {
        let Some(player) = self.player(origin) else {
            return false;
        };
        let level = player.level_index();
        let [y_rot, x_rot] = player.rotation();
        let owner = NewOwner {
            uuid: Some(player.uuid()),
            id: Some(player.entity_id()),
        };
        let Some(entity) = self.entities[level].get_mut(target) else {
            return false;
        };
        redirectable(entity.kind) && aim_deflect(entity, Some(view_vector(x_rot, y_rot)), owner)
    }
}
