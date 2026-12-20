use calcite_java::hash_bucket;

use super::activity::Activity;
use super::behavior::meets;
use super::kinds::MemoryKind;
use super::memory::{Memories, MemoryStatus};
use super::schedule::Schedule;

const SCHEDULE_UPDATE_DELAY: i64 = 20;
const NEVER_UPDATED: i64 = -9999;
pub(super) const ACTIVITY_MAP_CAPACITY: usize = 16;

pub(super) fn activity_bucket(activity: Activity) -> usize {
    hash_bucket(activity.java_hash(), ACTIVITY_MAP_CAPACITY)
}

#[derive(Clone, Debug)]
pub struct Mind {
    pub memories: Memories,
    schedule: Option<Schedule>,
    requirements: Vec<(Activity, Vec<(MemoryKind, MemoryStatus)>)>,
    erased_on_stop: Vec<(Activity, Vec<MemoryKind>)>,
    core: Vec<Activity>,
    active: Vec<Activity>,
    default_activity: Activity,
    last_schedule_update: i64,
}

impl Default for Mind {
    fn default() -> Mind {
        let mut mind = Mind {
            memories: Memories::default(),
            schedule: None,
            requirements: Vec::new(),
            erased_on_stop: Vec::new(),
            core: vec![Activity::Core],
            active: Vec::new(),
            default_activity: Activity::Idle,
            last_schedule_update: NEVER_UPDATED,
        };
        mind.use_default_activity();
        mind
    }
}

impl Mind {
    pub(super) fn require(
        &mut self,
        activity: Activity,
        conditions: Vec<(MemoryKind, MemoryStatus)>,
        erased_on_stop: Vec<MemoryKind>,
    ) {
        match self
            .requirements
            .iter_mut()
            .find(|(owner, _)| *owner == activity)
        {
            Some(entry) => entry.1 = conditions,
            None => self.requirements.push((activity, conditions)),
        }
        if erased_on_stop.is_empty() {
            return;
        }
        match self
            .erased_on_stop
            .iter_mut()
            .find(|(owner, _)| *owner == activity)
        {
            Some(entry) => entry.1 = erased_on_stop,
            None => self.erased_on_stop.push((activity, erased_on_stop)),
        }
    }

    pub fn schedule(&self) -> Option<Schedule> {
        self.schedule
    }

    pub fn set_schedule(&mut self, schedule: Schedule) {
        self.schedule = Some(schedule);
    }

    pub fn set_core_activities(&mut self, activities: &[Activity]) {
        self.core = activities.to_vec();
    }

    pub fn set_default_activity(&mut self, activity: Activity) {
        self.default_activity = activity;
    }

    pub fn is_active(&self, activity: Activity) -> bool {
        self.active.contains(&activity)
    }

    pub fn active_activities(&self) -> Vec<Activity> {
        let mut active = self.active.clone();
        active.sort_by_key(|&activity| activity_bucket(activity));
        active
    }

    pub fn active_non_core_activity(&self) -> Option<Activity> {
        self.active_activities()
            .into_iter()
            .find(|activity| !self.core.contains(activity))
    }

    pub fn use_default_activity(&mut self) {
        self.set_active_activity(self.default_activity);
    }

    pub fn set_active_activity_if_possible(&mut self, activity: Activity) {
        if self.requirements_met(activity) {
            self.set_active_activity(activity);
        } else {
            self.use_default_activity();
        }
    }

    pub fn set_active_activity_to_first_valid(&mut self, activities: &[Activity]) {
        if let Some(&activity) = activities
            .iter()
            .find(|&&activity| self.requirements_met(activity))
        {
            self.set_active_activity(activity);
        }
    }

    pub fn update_activity_from_schedule(
        &mut self,
        game_time: i64,
        scheduled: impl FnOnce(Schedule) -> Activity,
    ) {
        if game_time - self.last_schedule_update <= SCHEDULE_UPDATE_DELAY {
            return;
        }
        self.last_schedule_update = game_time;
        let activity = self.schedule.map_or(Activity::Idle, scheduled);
        if !self.active.contains(&activity) {
            self.set_active_activity_if_possible(activity);
        }
    }

    fn set_active_activity(&mut self, activity: Activity) {
        if self.is_active(activity) {
            return;
        }
        for old in &self.active {
            if *old == activity {
                continue;
            }
            if let Some((_, erased)) = self.erased_on_stop.iter().find(|(owner, _)| owner == old) {
                erased.iter().for_each(|&kind| self.memories.erase(kind));
            }
        }
        self.active.clear();
        for &activity in self.core.iter().chain([activity].iter()) {
            if !self.active.contains(&activity) {
                self.active.push(activity);
            }
        }
    }

    fn requirements_met(&self, activity: Activity) -> bool {
        self.requirements
            .iter()
            .find(|(owner, _)| *owner == activity)
            .is_some_and(|(_, conditions)| meets(&self.memories, conditions))
    }
}
