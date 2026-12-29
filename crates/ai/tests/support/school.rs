use calcite_ai::{FishView, MobView, SchoolView, Schoolmate, SwimmerView, is_follower};

use super::world::{World, pig_box};

const SEA_TOP: i32 = 6;
const MAX_SCHOOL_SIZE: i32 = 8;

#[derive(Clone, Copy, Debug)]
pub struct Shoal {
    pub leader: Option<i32>,
    pub size: i32,
}

impl Default for Shoal {
    fn default() -> Shoal {
        Shoal {
            leader: None,
            size: 1,
        }
    }
}

impl World {
    pub fn shoal(&self, fish: i32) -> Shoal {
        self.hunt.shoals.get(&fish).copied().unwrap_or_default()
    }

    fn shoal_mut(&mut self, fish: i32) -> &mut Shoal {
        self.hunt.shoals.entry(fish).or_default()
    }

    fn follows(&self, fish: i32) -> bool {
        self.shoal(fish)
            .leader
            .and_then(|leader| self.glimpse(leader))
            .is_some_and(|leader| leader.alive)
    }

    pub fn other_starts_following(&mut self, follower: i32, leader: i32) {
        self.start_following(follower, leader);
    }

    pub fn other_stops_following(&mut self, follower: i32) {
        if let Some(leader) = self.shoal_mut(follower).leader.take() {
            self.shoal_mut(leader).size -= 1;
        }
    }

    pub fn other_follows(&self, fish: i32) -> bool {
        self.follows(fish)
    }
}

impl SwimmerView for World {
    fn swimmable(&self, [x, y, z]: [i32; 3]) -> bool {
        self.thinking.pond.water([x, y, z])
            || self.hunt.flooded && (0..SEA_TOP).contains(&y) && !self.stone([x, y, z])
    }
}

impl FishView for World {
    fn can_random_swim(&self) -> bool {
        !is_follower(self)
    }
}

impl SchoolView for World {
    fn leader(&self) -> Option<i32> {
        self.shoal(self.id).leader
    }

    fn has_followers(&self) -> bool {
        self.shoal(self.id).size > 1
    }

    fn school_size(&self, fish: i32) -> i32 {
        self.shoal(fish).size
    }

    fn max_school_size(&self) -> i32 {
        MAX_SCHOOL_SIZE
    }

    fn schoolmates(&self, inflate: [f64; 3]) -> Vec<Schoolmate> {
        let (low, high) = pig_box(self.body.position);
        let low = [0, 1, 2].map(|axis| low[axis] - inflate[axis]);
        let high = [0, 1, 2].map(|axis| high[axis] + inflate[axis]);
        let nearby = self.pigs.iter().filter(|fish| {
            let (min, max) = pig_box(fish.position);
            (0..3).all(|axis| low[axis] < max[axis] && high[axis] > min[axis])
        });
        std::iter::once(self.id)
            .chain(nearby.map(|fish| fish.id))
            .map(|id| {
                let size = self.shoal(id).size;
                Schoolmate {
                    id,
                    follower: self.follows(id),
                    can_be_followed: size > 1 && size < MAX_SCHOOL_SIZE,
                }
            })
            .collect()
    }

    fn start_following(&mut self, follower: i32, leader: i32) {
        self.shoal_mut(follower).leader = Some(leader);
        self.shoal_mut(leader).size += 1;
    }

    fn stop_following(&mut self) {
        let id = self.id;
        self.other_stops_following(id);
    }
}
