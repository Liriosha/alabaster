use calcite_data::damage_type_ids::FIREWORKS;

use super::members::Living as Target;
use super::projectile::{RocketBlast, collision_context, rocket_tuning};
use crate::game::Game;
use crate::game::explosion::Source;
use crate::game::play::DamageSource;

const SIGHT_STEPS: u32 = 2;
const SIGHT_STEP: f64 = 0.5;

fn distance_squared(from: [f64; 3], to: [f64; 3]) -> f64 {
    let [x, y, z] = [0, 1, 2].map(|axis| to[axis] - from[axis]);
    x * x + y * y + z * z
}

fn falloff(damage: f32, distance: f64, radius: f64) -> f32 {
    damage * ((radius - distance) / radius).sqrt() as f32
}

impl Game {
    fn rocket_sees(&self, level: usize, rocket: i32, center: [f64; 3], target: &Target) -> bool {
        let Some(entity) = self.entities[level].get(rocket) else {
            return false;
        };
        let context = collision_context(entity);
        let place = &self.shared.world.levels[level];
        let [x, y, z] = target.position;
        (0..SIGHT_STEPS).any(|step| {
            place
                .clip_colliders_for(
                    center,
                    [x, y + target.height * SIGHT_STEP * f64::from(step), z],
                    &context,
                )
                .miss
        })
    }

    fn fireworks_damage(
        &self,
        level: usize,
        rocket: i32,
        owner: Option<u128>,
    ) -> Option<DamageSource> {
        let direct = self.entities[level].get(rocket).map(Source::of)?;
        let mut source = DamageSource::of(FIREWORKS.get());
        source.direct = Some(self.source_culprit(&direct));
        source.causing = owner.and_then(|owner| self.culprit_of(level, owner));
        Some(source)
    }

    pub(in crate::game) fn boost_glider(
        &mut self,
        connection: crate::messages::ConnectionId,
        delta: [f64; 3],
    ) {
        if let Some(player) = self.player_mut(connection) {
            player.push_glide(delta);
        }
    }

    pub(in crate::game) fn rocket_blast(&mut self, level: usize, rocket: i32, blast: &RocketBlast) {
        let Some(source) = self.fireworks_damage(level, rocket, blast.owner) else {
            return;
        };
        let attached = blast
            .attached
            .and_then(|id| self.entities[level].member(id));
        if let Some(member) = attached {
            self.hurt_member(level, member, &source, blast.damage);
        }
        let radius = rocket_tuning().blast_radius;
        let area = blast.area.inflate([radius; 3]);
        for target in self.living_near(level, &area) {
            let distance_squared = distance_squared(blast.center, target.position);
            if Some(target.member) == attached
                || distance_squared > radius * radius
                || !self.rocket_sees(level, rocket, blast.center, &target)
            {
                continue;
            }
            let mut source = source.clone();
            source.projectile_motion = Some([
                target.position[0] - blast.center[0],
                target.position[2] - blast.center[2],
            ]);
            self.hurt_member(
                level,
                target.member,
                &source,
                falloff(blast.damage, distance_squared.sqrt(), radius),
            );
        }
    }
}
