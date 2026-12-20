use crate::game::Game;
use crate::game::play::body::Place;

impl Game {
    pub(super) fn jump_mobs(&mut self, level: usize, jumpers: &[i32]) {
        for &id in jumpers {
            self.affect_mob(level, id, |entity, place, _| {
                let physique = super::mob::physique(entity);
                let size = entity.size();
                entity.body.jump_from_ground(
                    &Place {
                        world: place.world,
                        level: place.level,
                        size,
                    },
                    &physique,
                );
            });
        }
    }
}
