use calcite_data::{BlockState, Direction};
use calcite_java::mth::wrap_degrees;
use calcite_physics::block_collision_shape;
use calcite_random::RandomSource;
use calcite_worldgen::feature::LevelReader;

use super::golems::legacy_iron_golem_spot;
use super::natural::{Spawning, spawn_box};
use super::obstruction::check_spawn_obstruction;
use crate::game::entities::create_entity;
use crate::game::entities::mob::{Circumstances, NoHost, SpawnReason, face, finalize_spawn_in};
use crate::game::entity_collisions::no_hard_collision;
use crate::game::shared::next_id;
use crate::physics::{Aabb, Fluids, no_collision_in};
use crate::world::interaction::within_border;

const FULL_TURN: f32 = 360.0;
const LEAVES: &str = "minecraft:leaves";

#[derive(Clone, Copy)]
pub enum SpawnStrategy {
    LegacyIronGolem,
    OnTopOfCollider,
    OnTopOfColliderNoLeaves,
}

pub struct MobSpawnTry {
    pub kind: usize,
    pub reason: SpawnReason,
    pub attempts: i32,
    pub range_xz: i32,
    pub range_y: i32,
    pub strategy: SpawnStrategy,
    pub check_collisions: bool,
}

#[derive(Default)]
pub struct MobSpawnAttempt {
    pub mob: Option<i32>,
    pub created: Vec<[f64; 3]>,
}

fn spot_center([x, y, z]: [i32; 3]) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

impl Spawning<'_> {
    pub fn try_spawn_mob(&mut self, start: [i32; 3], attempt: &MobSpawnTry) -> MobSpawnAttempt {
        let mut result = MobSpawnAttempt::default();
        for _ in 0..attempt.attempts {
            let dx = self
                .level
                .random
                .next_int_between_inclusive(-attempt.range_xz, attempt.range_xz);
            let dz = self
                .level
                .random
                .next_int_between_inclusive(-attempt.range_xz, attempt.range_xz);
            let search = [start[0] + dx, start[1] + attempt.range_y, start[2] + dz];
            if !within_border(&self.level.border, search) {
                continue;
            }
            let Some(spot) = self.spawn_spot(search, attempt.range_y, attempt.strategy) else {
                continue;
            };
            if attempt.check_collisions
                && !self.fits_without_collision(spawn_box(attempt.kind, spot_center(spot)))
            {
                continue;
            }
            let Some(mut mob) = create_entity(attempt.kind, next_id(self.ids)) else {
                continue;
            };
            let yaw = wrap_degrees(self.level.random.next_float() * FULL_TURN);
            mob.snap_to(spot_center(spot));
            face(&mut mob, yaw);
            let spawn = Circumstances::unrated(self.level.biome_id(spot), attempt.reason);
            finalize_spawn_in(
                &mut mob,
                &spawn,
                &mut self.level.random,
                &mut None,
                &mut NoHost,
            );
            result.created.push(mob.body.position);
            if check_spawn_obstruction(&mob, self) {
                let id = mob.id;
                self.spawned.push(id);
                self.entities.insert(mob);
                result.mob = Some(id);
                return result;
            }
        }
        result
    }

    fn fits_without_collision(&self, area: Aabb) -> bool {
        no_collision_in(self.level, area, Fluids::Pass)
            && no_hard_collision(self.entities, &area, None)
    }

    fn spawn_spot(
        &self,
        [x, top, z]: [i32; 3],
        range_y: i32,
        strategy: SpawnStrategy,
    ) -> Option<[i32; 3]> {
        let mut above = self.level.block([x, top, z]);
        for y in (top - 2 * range_y - 1..top).rev() {
            let current = self.level.block([x, y, z]);
            if self.can_spawn_on(strategy, [x, y, z], current, above) {
                return Some([x, y + 1, z]);
            }
            above = current;
        }
        None
    }

    fn can_spawn_on(
        &self,
        strategy: SpawnStrategy,
        [x, y, z]: [i32; 3],
        current: BlockState,
        above: BlockState,
    ) -> bool {
        let on_collider = || {
            block_collision_shape(above, &*self.level, [x, y + 1, z]).is_empty()
                && LevelReader::collision_face_full(&*self.level, current, [x, y, z], Direction::Up)
        };
        match strategy {
            SpawnStrategy::LegacyIronGolem => legacy_iron_golem_spot(current, above),
            SpawnStrategy::OnTopOfCollider => on_collider(),
            SpawnStrategy::OnTopOfColliderNoLeaves => !current.is_in_tag(LEAVES) && on_collider(),
        }
    }
}
