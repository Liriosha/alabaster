use crate::brain::activity::Activity;
use crate::brain::behavior::{Conditions, Task, Trigger};
use crate::brain::keys::{JOB_SITE, NEAREST_LIVING_ENTITIES, POTENTIAL_JOB_SITE};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{GlobalPos, MemoryStatus, MemoryType, MemoryValue};

use super::poi::closer_to_center_than;
use super::view::{VillagerFacts, VillagerView};
use crate::brain::behaviors::set_walk_and_look_target_memories;
use crate::brain::memory::PositionTracker;

const ASSIGN_DISTANCE: f64 = 2.0;
const PROFESSION_EVENT: u8 = 14;
pub const GO_TO_JOB_SITE_TICKS: i32 = 1200;

fn nearby_villagers<C: VillagerView>(mob: &C) -> Vec<(i32, VillagerFacts)> {
    let Some(nearby) = mob
        .memories()
        .get(NEAREST_LIVING_ENTITIES)
        .map(|nearby| nearby.0.clone())
    else {
        return Vec::new();
    };
    let me = mob.me();
    nearby
        .into_iter()
        .filter(|&id| id != me)
        .filter_map(|id| {
            mob.villager(id)
                .filter(|(_, alive)| *alive)
                .map(|(facts, _)| (id, facts))
        })
        .collect()
}

fn global_memory_of<C: VillagerView>(mob: &C, other: i32, kind: MemoryKind) -> Option<GlobalPos> {
    match mob.memory_of(other, kind) {
        Some(MemoryValue::Global(at)) => Some(at),
        _ => None,
    }
}

fn erase_job_site<C: VillagerView>(mob: &mut C, villager: i32) {
    if villager == mob.me() {
        mob.memories_mut().erase(MemoryKind::JobSite);
    } else {
        mob.remember_for(villager, MemoryKind::JobSite, None);
    }
}

pub struct PoiCompetitorScan;

const COMPETITOR_CONDITIONS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::JobSite, MemoryStatus::ValuePresent),
    (MemoryKind::Mobs, MemoryStatus::ValuePresent),
];

impl<C: VillagerView> Trigger<C> for PoiCompetitorScan {
    fn conditions(&self) -> &Conditions {
        &COMPETITOR_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let Some(at) = mob.memories().get(JOB_SITE).cloned() else {
            return true;
        };
        let Some(kind) = mob.poi_type(&GlobalPos {
            dimension: mob.dimension(),
            pos: at.pos,
        }) else {
            return true;
        };
        let mut winner = (mob.me(), mob.facts());
        for (id, facts) in nearby_villagers(mob) {
            let competes = global_memory_of(mob, id, MemoryKind::JobSite)
                .is_some_and(|site| site == at)
                && mob.holds_job_site(facts.profession, kind);
            if !competes {
                continue;
            }
            let (keep, loser) = if winner.1.xp > facts.xp {
                (winner, id)
            } else {
                ((id, facts), winner.0)
            };
            erase_job_site(mob, loser);
            winner = keep;
        }
        true
    }
}

pub struct YieldJobSite {
    speed: f32,
}

impl YieldJobSite {
    pub fn new(speed: f32) -> YieldJobSite {
        YieldJobSite { speed }
    }
}

const YIELD_CONDITIONS: [(MemoryKind, MemoryStatus); 5] = [
    (MemoryKind::PotentialJobSite, MemoryStatus::ValuePresent),
    (MemoryKind::JobSite, MemoryStatus::ValueAbsent),
    (MemoryKind::Mobs, MemoryStatus::ValuePresent),
    (MemoryKind::WalkTarget, MemoryStatus::Registered),
    (MemoryKind::LookTarget, MemoryStatus::Registered),
];

fn nearby_wants_job_site<C: VillagerView>(
    mob: &mut C,
    kind: u16,
    villager: i32,
    facts: VillagerFacts,
    pos: [i32; 3],
) -> bool {
    if mob
        .memory_of(villager, MemoryKind::PotentialJobSite)
        .is_some()
    {
        return false;
    }
    if !mob.holds_job_site(facts.profession, kind) {
        return false;
    }
    match global_memory_of(mob, villager, MemoryKind::JobSite) {
        None => {
            let range = mob.poi_valid_range(kind);
            mob.path_reaches_for(villager, pos, range)
        }
        Some(site) => site.pos == pos,
    }
}

impl<C: VillagerView> Trigger<C> for YieldJobSite {
    fn conditions(&self) -> &Conditions {
        &YIELD_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if mob.baby() || !mob.unemployed(mob.facts().profession) {
            return false;
        }
        let Some(pos) = mob.memories().get(POTENTIAL_JOB_SITE).map(|at| at.pos) else {
            return false;
        };
        let Some(kind) = mob.poi_type(&GlobalPos {
            dimension: mob.dimension(),
            pos,
        }) else {
            return true;
        };
        let taker = nearby_villagers(mob)
            .into_iter()
            .find(|&(id, facts)| nearby_wants_job_site(mob, kind, id, facts, pos));
        let Some((villager, _)) = taker else {
            return true;
        };
        mob.memories_mut().erase(MemoryKind::WalkTarget);
        mob.memories_mut().erase(MemoryKind::LookTarget);
        mob.memories_mut().erase(MemoryKind::PotentialJobSite);
        if mob.memory_of(villager, MemoryKind::JobSite).is_none() {
            set_walk_and_look_target_memories(
                mob,
                villager,
                PositionTracker::Block(pos),
                self.speed,
                1,
            );
            let at = GlobalPos {
                dimension: mob.dimension(),
                pos,
            };
            mob.remember_for(villager, MemoryKind::PotentialJobSite, Some(at.wrap()));
            mob.note_poi_update(pos);
        }
        true
    }
}

pub struct GoToPotentialJobSite {
    speed: f32,
}

impl GoToPotentialJobSite {
    pub fn new(speed: f32) -> GoToPotentialJobSite {
        GoToPotentialJobSite { speed }
    }
}

const GO_TO_JOB_SITE_CONDITIONS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::PotentialJobSite, MemoryStatus::ValuePresent)];

impl<C: VillagerView> Task<C> for GoToPotentialJobSite {
    fn entry_condition(&self) -> &Conditions {
        &GO_TO_JOB_SITE_CONDITIONS
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        mob.mind()
            .active_non_core_activity()
            .is_none_or(|activity| {
                matches!(activity, Activity::Idle | Activity::Work | Activity::Play)
            })
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        mob.memories().has(MemoryKind::PotentialJobSite)
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        let Some(pos) = mob.memories().get(POTENTIAL_JOB_SITE).map(|at| at.pos) else {
            return;
        };
        let me = mob.me();
        set_walk_and_look_target_memories(mob, me, PositionTracker::Block(pos), self.speed, 1);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if let Some(at) = mob.memories().get(POTENTIAL_JOB_SITE).cloned() {
            if mob.poi_type(&at).is_some() {
                mob.release_poi(&at);
            }
            mob.note_poi_update(at.pos);
        }
        mob.memories_mut().erase(MemoryKind::PotentialJobSite);
    }
}

pub struct AssignProfessionFromJobSite;

const ASSIGN_CONDITIONS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::PotentialJobSite, MemoryStatus::ValuePresent),
    (MemoryKind::JobSite, MemoryStatus::Registered),
];

impl<C: VillagerView> Trigger<C> for AssignProfessionFromJobSite {
    fn conditions(&self) -> &Conditions {
        &ASSIGN_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let Some(at) = mob.memories().get(POTENTIAL_JOB_SITE).cloned() else {
            return false;
        };
        if !closer_to_center_than(at.pos, mob.position(), ASSIGN_DISTANCE) {
            return false;
        }
        mob.memories_mut().erase(MemoryKind::PotentialJobSite);
        mob.memories_mut().set(JOB_SITE, at.clone());
        mob.entity_event(mob.me(), PROFESSION_EVENT);
        if !mob.unemployed(mob.facts().profession) {
            return true;
        }
        if let Some(profession) = mob
            .poi_type(&at)
            .and_then(|kind| mob.profession_holding(kind))
        {
            mob.set_profession(profession);
            mob.refresh_brain();
        }
        true
    }
}

pub struct ResetProfession;

const RESET_CONDITIONS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::JobSite, MemoryStatus::ValueAbsent)];

impl<C: VillagerView> Trigger<C> for ResetProfession {
    fn conditions(&self) -> &Conditions {
        &RESET_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let facts = mob.facts();
        let can_be_fired = !mob.unemployed(facts.profession) && !mob.nitwit(facts.profession);
        if !can_be_fired || facts.xp != 0 || facts.level > 1 {
            return false;
        }
        let none = mob.unemployed_profession();
        mob.set_profession(none);
        mob.refresh_brain();
        true
    }
}
