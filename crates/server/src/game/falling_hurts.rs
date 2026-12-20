use super::Game;
use super::entities::falling_land::FallingHurt;
use super::entities::mob::dead_or_dying;
use super::entities::{Behavior, Member};
use super::play::DamageSource;

impl Game {
    pub(super) fn falling_hurt(&mut self, level: usize, falling: i32, hurt: &FallingHurt) {
        let culprit = self.culprit_of(level, hurt.falling);
        let source = DamageSource {
            causing: culprit.clone(),
            direct: culprit,
            ..DamageSource::of(hurt.kind)
        };
        let victims: Vec<Member> = self.entities[level]
            .members_near(&hurt.area)
            .into_iter()
            .filter(|member| {
                *member != Member::Entity(falling) && self.falling_victim(level, *member, hurt)
            })
            .collect();
        for victim in victims {
            self.hurt_member(level, victim, &source, hurt.damage);
        }
    }

    fn falling_victim(&self, level: usize, member: Member, hurt: &FallingHurt) -> bool {
        match member {
            Member::Player(connection) => self.player(connection).is_some_and(|player| {
                player.is_alive()
                    && !player.is_creative()
                    && !player.is_spectator()
                    && player.bounding_box(&self.shared).intersects(&hurt.area)
            }),
            Member::Entity(id) => self.entities[level].get(id).is_some_and(|entity| {
                matches!(entity.behavior, Behavior::Mob(_))
                    && !entity.removed
                    && !dead_or_dying(entity)
                    && entity.body.area(entity.size()).intersects(&hurt.area)
            }),
        }
    }
}
