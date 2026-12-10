use crate::brain::Activity;
use crate::brain::behavior::{Conditions, Task, Trigger};
use crate::brain::keys::HURT_BY_ENTITY;
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, MemoryStatus};
use crate::brain::view::BrainMob;
use crate::brain::village_sensors::GolemSummonerView;

const GOLEM_CHECK_INTERVAL: i64 = 100;
const PANIC_GOLEM_VILLAGERS: i32 = 3;
const SAFE_DISTANCE_SQR: f64 = 36.0;

const NO_CONDITIONS: [(MemoryKind, MemoryStatus); 0] = [];
const CALM_CONDITIONS: [(MemoryKind, MemoryStatus); 3] = [
    (MemoryKind::HurtBy, MemoryStatus::Registered),
    (MemoryKind::HurtByEntity, MemoryStatus::Registered),
    (MemoryKind::NearestHostile, MemoryStatus::Registered),
];
const PANIC_ERASED: [MemoryKind; 5] = [
    MemoryKind::Path,
    MemoryKind::WalkTarget,
    MemoryKind::LookTarget,
    MemoryKind::BreedTarget,
    MemoryKind::InteractionTarget,
];

fn scared<C: BrainMob>(mob: &C) -> bool {
    mob.memories().has(MemoryKind::HurtBy) || mob.memories().has(MemoryKind::NearestHostile)
}

pub struct VillagerPanicTrigger;

impl<C: GolemSummonerView> Task<C> for VillagerPanicTrigger {
    fn entry_condition(&self) -> &Conditions {
        &NO_CONDITIONS
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        scared(mob)
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        if !scared(mob) {
            return;
        }
        if !mob.mind().is_active(Activity::Panic) {
            for kind in PANIC_ERASED {
                mob.memories_mut().erase(kind);
            }
        }
        mob.mind_mut()
            .set_active_activity_if_possible(Activity::Panic);
    }

    fn tick(&mut self, mob: &mut C, time: i64) {
        if time % GOLEM_CHECK_INTERVAL == 0 {
            mob.spawn_golem_if_needed(PANIC_GOLEM_VILLAGERS);
        }
    }
}

pub struct VillagerCalmDown;

impl<C: BrainMob> Trigger<C> for VillagerCalmDown {
    fn conditions(&self) -> &Conditions {
        &CALM_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let near_attacker = mob
            .memories()
            .get_copy(HURT_BY_ENTITY)
            .and_then(|EntityRef(id)| mob.living(id))
            .is_some_and(|attacker| {
                mob.position()
                    .iter()
                    .zip(attacker.glimpse.position)
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum::<f64>()
                    <= SAFE_DISTANCE_SQR
            });
        if !mob.memories().has(MemoryKind::HurtBy)
            && !mob.memories().has(MemoryKind::NearestHostile)
            && !near_attacker
        {
            mob.memories_mut().erase(MemoryKind::HurtBy);
            mob.memories_mut().erase(MemoryKind::HurtByEntity);
            mob.update_activity_from_schedule();
        }
        true
    }
}
