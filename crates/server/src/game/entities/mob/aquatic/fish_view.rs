use calcite_ai::{FishView, MobView, SchoolView, Schoolmate};
use calcite_random::RandomSource;

use super::super::view::MobCtx;
use super::super::{MobKind, state};
use super::Aquatic;
use super::fish::Fish;
use crate::game::entities::Entities;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;

pub enum Schooling {
    Join { follower: i32, leader: i32 },
    Shrink(i32),
}

pub fn fish_of(entity: &Entity) -> Option<&Fish> {
    match &state(entity)?.kind {
        MobKind::Aquatic(Aquatic::Fish(fish)) => Some(fish),
        _ => None,
    }
}

impl MobCtx<'_> {
    fn fish(&self) -> Option<&Fish> {
        match self.aquatic.as_deref() {
            Some(Aquatic::Fish(fish)) => Some(fish),
            _ => None,
        }
    }

    fn fish_mut(&mut self) -> Option<&mut Fish> {
        match self.aquatic.as_deref_mut() {
            Some(Aquatic::Fish(fish)) => Some(fish),
            _ => None,
        }
    }

    fn school_size_of(&self, id: i32) -> i32 {
        if id == self.id {
            return self.fish().map_or(1, |fish| fish.school_size);
        }
        self.store
            .get(id)
            .and_then(fish_of)
            .map_or(1, |fish| fish.school_size)
    }

    fn mate(&self, id: i32) -> Option<Schoolmate> {
        if id == self.id {
            let fish = self.fish()?;
            let follower = fish
                .leader
                .and_then(|leader| self.glimpse(leader))
                .is_some_and(|leader| leader.alive);
            return Some(Schoolmate {
                id,
                follower,
                can_be_followed: fish.school_size > 1 && fish.school_size < fish.max_school_size(),
            });
        }
        let entity = self.store.get(id)?;
        let fish = fish_of(entity)?;
        let follower = fish
            .leader
            .and_then(|leader| self.glimpse(leader))
            .is_some_and(|leader| leader.alive);
        Some(Schoolmate {
            id,
            follower,
            can_be_followed: fish.school_size > 1 && fish.school_size < fish.max_school_size(),
        })
    }
}

impl SchoolView for MobCtx<'_> {
    fn leader(&self) -> Option<i32> {
        self.fish()?.leader
    }

    fn has_followers(&self) -> bool {
        self.fish().is_some_and(|fish| fish.school_size > 1)
    }

    fn school_size(&self, fish: i32) -> i32 {
        self.school_size_of(fish)
    }

    fn max_school_size(&self) -> i32 {
        self.fish().map_or(1, Fish::max_school_size)
    }

    fn schoolmates(&self, inflate: [f64; 3]) -> Vec<Schoolmate> {
        let area = self.nearby_box(inflate);
        self.store
            .search_around(&area, self.id)
            .into_iter()
            .filter(|&id| {
                id == self.id
                    || self
                        .store
                        .get(id)
                        .is_some_and(|other| other.kind == self.kind)
            })
            .filter_map(|id| self.mate(id))
            .collect()
    }

    fn start_following(&mut self, follower: i32, leader: i32) {
        let me = self.id;
        if let Some(fish) = self.fish_mut() {
            if follower == me {
                fish.leader = Some(leader);
            }
            if leader == me {
                fish.school_size += 1;
            }
        }
        if follower != me || leader != me {
            self.effects
                .push(Effect::School(Schooling::Join { follower, leader }));
        }
    }

    fn stop_following(&mut self) {
        let Some(leader) = self.fish_mut().and_then(|fish| fish.leader.take()) else {
            return;
        };
        self.effects.push(Effect::School(Schooling::Shrink(leader)));
    }
}

impl FishView for MobCtx<'_> {
    fn can_random_swim(&self) -> bool {
        let Some(fish) = self.fish() else {
            return true;
        };
        !fish.schooling()
            || !fish
                .leader
                .and_then(|leader| self.glimpse(leader))
                .is_some_and(|leader| leader.alive)
    }
}

pub fn school(entity: &mut Entity, me: i32, schooling: &Schooling) {
    let MobKind::Aquatic(Aquatic::Fish(fish)) =
        &mut super::super::mob_mut(&mut entity.behavior).kind
    else {
        return;
    };
    match *schooling {
        Schooling::Join { follower, leader } => {
            if follower == me {
                fish.leader = Some(leader);
            }
            if leader == me {
                fish.school_size += 1;
            }
        }
        Schooling::Shrink(leader) if leader == me => fish.school_size -= 1,
        Schooling::Shrink(_) => {}
    }
}

pub fn schooled(schooling: &Schooling, me: i32) -> Vec<i32> {
    match *schooling {
        Schooling::Join { follower, leader } => [follower, leader]
            .into_iter()
            .filter(|&id| id != me)
            .fold(Vec::new(), |mut ids, id| {
                if !ids.contains(&id) {
                    ids.push(id);
                }
                ids
            }),
        Schooling::Shrink(leader) => vec![leader],
    }
}

const SCHOOL_CHECK_ODDS: i32 = 200;
const SCHOOL_CHECK_HIT: i32 = 1;
const SCHOOL_CHECK_REACH: [f64; 3] = [8.0, 8.0, 8.0];

pub fn school_tick(entity: &mut Entity, store: &Entities, level_random: &mut impl RandomSource) {
    let kind = entity.kind;
    let area = entity.body.area(entity.size()).inflate(SCHOOL_CHECK_REACH);
    let MobKind::Aquatic(Aquatic::Fish(fish)) =
        &mut super::super::mob_mut(&mut entity.behavior).kind
    else {
        return;
    };
    if !fish.schooling()
        || fish.school_size <= 1
        || level_random.next_int_bounded(SCHOOL_CHECK_ODDS) != SCHOOL_CHECK_HIT
    {
        return;
    }
    let neighbors = store
        .search(&area)
        .into_iter()
        .filter(|&id| store.get(id).is_some_and(|other| other.kind == kind))
        .count()
        + 1;
    if neighbors <= 1 {
        fish.school_size = 1;
    }
}
