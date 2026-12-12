mod bar;
mod raid;
mod save;

pub use save::RAIDS_FILE;

use calcite_java::OpenHashMap;

pub use bar::{Outbox, Title, Viewer};
pub use raid::{
    HERO_DURATION, LOW_MOB_THRESHOLD, MAX_CELEBRATION_TICKS, MAX_OMEN_LEVEL, Member,
    POST_RAID_TICK_LIMIT, PRE_RAID_TICKS, RAID_TIMEOUT_TICKS, Raid, RaiderType, Status,
    bonus_spawns, clamp_progress, easy_groups, hard_groups, normal_groups,
};

pub const VALID_RAID_RADIUS_SQR: f64 = 9216.0;
pub const RAID_REMOVAL_THRESHOLD_SQR: f64 = 12544.0;
const FIRST_ID: i32 = 1;
const DIRTY_INTERVAL: i32 = 200;

pub struct Raids {
    raids: OpenHashMap<i32, Raid>,
    next_id: i32,
    tick: i32,
    dirty: bool,
    pub outbox: Outbox,
}

impl Default for Raids {
    fn default() -> Raids {
        Raids {
            raids: OpenHashMap::default(),
            next_id: FIRST_ID,
            tick: 0,
            dirty: true,
            outbox: Outbox::new(),
        }
    }
}

pub fn dist_sqr(a: [i32; 3], b: [i32; 3]) -> f64 {
    (0..3)
        .map(|axis| f64::from(a[axis] - b[axis]).powi(2))
        .sum()
}

impl Raids {
    pub fn get(&self, id: i32) -> Option<&Raid> {
        self.raids.get(&id)
    }

    pub fn get_mut(&mut self, id: i32) -> Option<&mut Raid> {
        self.raids.get_mut(&id)
    }

    pub fn split(&mut self, id: i32) -> Option<(&mut Raid, &mut Outbox)> {
        Some((self.raids.get_mut(&id)?, &mut self.outbox))
    }

    pub fn take_outbox(&mut self) -> Outbox {
        std::mem::take(&mut self.outbox)
    }

    pub fn ids(&self) -> Vec<i32> {
        self.raids.keys().copied().collect()
    }

    pub fn raid_at(&self, pos: [i32; 3]) -> Option<i32> {
        self.nearby_raid(pos, VALID_RAID_RADIUS_SQR)
    }

    pub fn centers_in_chunk(&self, (x, z): (i32, i32)) -> Vec<[i32; 3]> {
        self.raids
            .values()
            .map(|raid| raid.center)
            .filter(|center| center[0] >> 4 == x && center[2] >> 4 == z)
            .collect()
    }

    pub fn nearby_raid(&self, pos: [i32; 3], max_dist_sqr: f64) -> Option<i32> {
        let mut closest = None;
        let mut closest_dist = max_dist_sqr;
        for (id, raid) in self.raids.iter() {
            let distance = dist_sqr(raid.center, pos);
            if raid.active && distance < closest_dist {
                closest = Some(*id);
                closest_dist = distance;
            }
        }
        closest
    }

    pub fn add(&mut self, raid: Raid) -> i32 {
        self.next_id += 1;
        let id = self.next_id;
        self.raids.insert(id, raid);
        id
    }

    pub fn remove(&mut self, id: i32) {
        self.raids.remove(&id);
        self.dirty = true;
    }

    pub fn advance(&mut self) {
        self.tick += 1;
    }

    pub fn settle(&mut self) {
        if self.tick % DIRTY_INTERVAL == 0 {
            self.dirty = true;
        }
    }

    pub fn set_dirty(&mut self) {
        self.dirty = true;
    }
}
