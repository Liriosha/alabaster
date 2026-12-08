use super::Entities;
use super::data::SynchedData;
use super::entity::{Behavior, Entity};
use super::mob::dragon::{self, PART_COUNT, PARTS, Part};
use crate::physics::Aabb;

pub struct DragonPart {
    pub id: i32,
    pub owner: i32,
    pub part: Part,
    pub position: [f64; 3],
    pub area: Aabb,
    pub removed: bool,
}

impl DragonPart {
    pub fn eye(&self) -> [f64; 3] {
        let [x, y, z] = self.position;
        let [_, height] = self.part.size();
        [x, y + f64::from(height * EYE_SCALE), z]
    }

    pub fn height(&self) -> f32 {
        self.part.size()[1]
    }
}

const EYE_SCALE: f32 = 0.85;

impl Entities {
    pub(super) fn index_parts(&mut self, entity: &Entity) {
        let Some(dragon) = dragon::dragon_of(entity) else {
            return;
        };
        for part in PARTS {
            let id = entity.id + 1 + part.index() as i32;
            self.dragon_parts.insert(id, entity.id);
            if let Some(data) = SynchedData::of_type(entity.kind) {
                let mut limb = Entity::new(id, entity.kind, Behavior::Limb(part), data);
                limb.body.position = dragon.part_position(part);
                self.limbs.insert(id, limb);
            }
        }
    }

    pub(super) fn unindex_parts(&mut self, entity: &Entity) {
        if dragon::is_dragon(entity) {
            for offset in 1..=PART_COUNT as i32 {
                self.dragon_parts.remove(&(entity.id + offset));
                self.limbs.remove(&(entity.id + offset));
            }
        }
    }

    pub(super) fn follow_parts(&mut self, entity: &Entity) {
        let Some(dragon) = dragon::dragon_of(entity) else {
            return;
        };
        for part in PARTS {
            if let Some(limb) = self.limbs.get_mut(&(entity.id + 1 + part.index() as i32)) {
                limb.body.position = dragon.part_position(part);
            }
        }
    }

    pub fn part_owner(&self, id: i32) -> Option<i32> {
        self.dragon_parts.get(&id).copied()
    }

    pub fn limb(&self, id: i32) -> Option<&Entity> {
        self.limbs.get(&id)
    }

    pub fn limb_mut(&mut self, id: i32) -> Option<&mut Entity> {
        self.limbs.get_mut(&id)
    }

    pub fn limbs_of(&self, dragon: i32) -> impl Iterator<Item = &Entity> {
        (1..=PART_COUNT as i32).filter_map(move |offset| self.limbs.get(&(dragon + offset)))
    }

    pub fn limbs(&self) -> impl Iterator<Item = &Entity> {
        self.limbs.values()
    }

    pub fn member_or_limb(&self, id: i32) -> Option<&Entity> {
        self.get(id).or_else(|| self.limb(id))
    }

    pub(super) fn seat_limb(&mut self, rider: i32, vehicle: i32) {
        let Some(mut limb) = self.limbs.remove(&rider) else {
            return;
        };
        if let Some(carrier) = self.member_or_limb_mut(vehicle) {
            super::riding::mount(&mut limb, carrier);
        }
        self.limbs.insert(rider, limb);
    }

    pub(super) fn forget_limb_rider(&mut self, rider: i32) {
        for limb in self.limbs.values_mut() {
            limb.passengers.retain(|passenger| *passenger != rider);
        }
    }

    pub fn member_or_limb_mut(&mut self, id: i32) -> Option<&mut Entity> {
        match self.members.contains_key(&id) {
            true => self
                .members
                .get_mut(&id)
                .map(|entity| self.reaches.lent(entity)),
            false => self.limbs.get_mut(&id),
        }
    }

    pub fn move_limb(&mut self, id: i32, position: [f64; 3]) {
        let Some(owner) = self.part_owner(id) else {
            return;
        };
        let Some(part) = dragon::part_of(id, owner) else {
            return;
        };
        if let Some(dragon) = self
            .members
            .get_mut(&owner)
            .map(|entity| self.reaches.lent(entity))
            .and_then(dragon::dragon_of_mut)
        {
            dragon.move_part(part, position);
        }
        if let Some(limb) = self.limbs.get_mut(&id) {
            limb.body.position = position;
        }
    }

    pub fn dragon_part(&self, id: i32) -> Option<DragonPart> {
        let owner = self.part_owner(id)?;
        let part = dragon::part_of(id, owner)?;
        let dragon = dragon::dragon_of(self.get(owner)?)?;
        let removed = self.limbs.get(&id).is_some_and(|limb| limb.removed);
        Some(DragonPart {
            id,
            owner,
            part,
            position: dragon.part_position(part),
            area: dragon.part_box(part),
            removed,
        })
    }

    pub fn parts_in(&self, area: &Aabb, except: Option<i32>) -> Vec<DragonPart> {
        self.dragon_parts
            .iter()
            .filter(|&(&id, &owner)| Some(id) != except && Some(owner) != except)
            .filter_map(|(&id, _)| self.dragon_part(id))
            .filter(|part| part.area.intersects(area))
            .collect()
    }
}
