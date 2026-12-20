use calcite_ai::Glimpse;
use calcite_ai::brain::Living;

use super::entity::Behavior;
use super::{Entities, mob};
use crate::world::pos_hash::{PosMap, PosSet};

#[derive(Clone, Copy)]
pub struct DepartedRaider {
    pub raid: i32,
    pub health: f32,
    pub leader: bool,
}

#[derive(Default)]
pub struct Departed {
    last_seen: PosMap<i32, Living>,
    last_glimpsed: PosMap<i32, Glimpse>,
    intact: PosSet<i32>,
    raiders: PosMap<i32, DepartedRaider>,
}

impl Departed {
    pub fn depart(&mut self, entity: &super::entity::Entity) {
        if let Some(raider) = mob::raider_of(entity)
            && let Some(raid) = raider.raid
        {
            let departed = DepartedRaider {
                raid,
                health: mob::health(&entity.data),
                leader: raider.patrol.leader,
            };
            self.raiders.insert(entity.id, departed);
        }
        if let Some(living) = mob::mob_living(entity, None) {
            self.depart_living(entity.id, living, mob::health(&entity.data) > 0.0);
        } else if matches!(entity.behavior, Behavior::Item(_)) {
            let mut glimpse = mob::entity_glimpse(entity);
            glimpse.alive = false;
            self.last_glimpsed.insert(entity.id, glimpse);
        }
    }

    pub fn depart_living(&mut self, id: i32, mut living: Living, intact: bool) {
        if intact {
            self.intact.insert(id);
        } else {
            self.intact.remove(&id);
        }
        living.glimpse.alive = false;
        self.last_seen.insert(id, living);
    }
}

fn id_bit(id: i32) -> u64 {
    1 << (id as u32 % u64::BITS)
}

impl Entities {
    pub fn departed(&self, id: i32) -> Option<Living> {
        self.departed.last_seen.get(&id).copied()
    }

    pub fn departed_glimpse(&self, id: i32) -> Option<Glimpse> {
        self.departed
            .last_seen
            .get(&id)
            .map(|living| living.glimpse)
            .or_else(|| self.departed.last_glimpsed.get(&id).copied())
    }

    pub(in crate::game) fn departed_raider(&self, id: i32) -> Option<DepartedRaider> {
        self.departed.raiders.get(&id).copied()
    }

    pub(in crate::game) fn forget_departed_raider(&mut self, id: i32) {
        self.departed.raiders.remove(&id);
    }

    pub(in crate::game) fn forget_departed_raid(&mut self, raid: i32) {
        self.departed
            .raiders
            .retain(|_, raider| raider.raid != raid);
    }

    pub fn depart_player(&mut self, id: i32, living: Living) {
        let intact = living.glimpse.alive;
        self.departed.depart_living(id, living, intact);
    }

    pub fn departed_intact(&self, id: i32) -> bool {
        self.departed.intact.contains(&id)
    }

    pub(in crate::game) fn prune_departed(&mut self) {
        if self.departed.last_seen.is_empty() && self.departed.last_glimpsed.is_empty() {
            return;
        }
        let mut wanted: Vec<i32> = self
            .departed
            .last_seen
            .keys()
            .chain(self.departed.last_glimpsed.keys())
            .copied()
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        let total = wanted.len();
        let mask = wanted.iter().fold(0u64, |mask, &id| mask | id_bit(id));
        let gone = |id: &i32| mask & id_bit(*id) != 0 && wanted.binary_search(id).is_ok();
        let mut remembered: PosSet<i32> = PosSet::default();
        for entity in self.members.values() {
            if remembered.len() == total {
                return;
            }
            let Behavior::Mob(mob) = &entity.behavior else {
                continue;
            };
            if let Some(thinker) = mob.thinker.as_deref() {
                remembered.extend(
                    thinker
                        .mind
                        .memories
                        .values()
                        .flat_map(|(_, value, _)| value.entities().iter().copied())
                        .filter(gone),
                );
            }
            remembered.extend(
                mob.selectors
                    .goals
                    .running()
                    .filter_map(|goal| goal.held_entity())
                    .filter(gone),
            );
        }
        self.departed
            .last_seen
            .retain(|id, _| remembered.contains(id));
        self.departed
            .last_glimpsed
            .retain(|id, _| remembered.contains(id));
        self.departed.intact.retain(|id| remembered.contains(id));
    }
}
