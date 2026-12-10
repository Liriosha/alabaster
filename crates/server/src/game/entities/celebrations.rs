use calcite_items::ItemStack;

use super::projectile::rocket::new_rocket;
use crate::game::Game;

impl Game {
    pub(super) fn launch_celebration_firework(
        &mut self,
        level: usize,
        id: i32,
        stack: &ItemStack,
        [x, y, z]: [f64; 3],
    ) {
        let Some(villager) = self.entities[level].get(id) else {
            return;
        };
        let eye_y = y + f64::from(villager.size().eye_height);
        let owner = (villager.uuid, id);
        if let Some(rocket) = new_rocket(
            self.shared.next_entity_id(),
            [x, eye_y, z],
            stack,
            Some(owner),
        ) {
            self.launch_entity(level, rocket, stack);
        }
    }
}
