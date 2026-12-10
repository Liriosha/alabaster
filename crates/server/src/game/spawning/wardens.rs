use calcite_data::entity_type_id;

use super::attempts::{MobSpawnTry, SpawnStrategy};
use super::natural::Spawning;
use crate::game::entities::mob::SpawnReason;

const WARDEN: &str = "minecraft:warden";
const SPAWN_ATTEMPTS: i32 = 20;
const SPAWN_RANGE_XZ: i32 = 5;
const SPAWN_RANGE_Y: i32 = 6;

#[derive(Default)]
pub struct WardenSummons {
    pub warden: Option<i32>,
    pub agitated: Vec<[f64; 3]>,
}

impl Spawning<'_> {
    pub fn try_spawn_warden(&mut self, start: [i32; 3]) -> WardenSummons {
        let Some(kind) = entity_type_id(WARDEN) else {
            return WardenSummons::default();
        };
        let attempt = MobSpawnTry {
            kind,
            reason: SpawnReason::Triggered,
            attempts: SPAWN_ATTEMPTS,
            range_xz: SPAWN_RANGE_XZ,
            range_y: SPAWN_RANGE_Y,
            strategy: SpawnStrategy::OnTopOfCollider,
            check_collisions: false,
        };
        let spawned = self.try_spawn_mob(start, &attempt);
        WardenSummons {
            warden: spawned.mob,
            agitated: spawned.created,
        }
    }
}
