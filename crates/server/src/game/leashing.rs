use calcite_protocol::play;

use super::Game;
use super::entities::leash::{self, AREA, Anchor, Unleashed};
use super::entities::mob::stack_of;
use super::entities::{create_entity, knot_kind, knot_pos, place_knot};
use crate::physics::Aabb;

const LEAD: &str = "minecraft:lead";
const RESTORE_GRACE: i32 = 100;

impl Game {
    pub(in crate::game) fn unleashed(&mut self, level: usize, id: i32, unleashed: Unleashed) {
        if let Some(at) = unleashed.lead_at {
            self.spawn_at_location(level, stack_of(LEAD), at);
        }
        if unleashed.packet {
            self.send_to_entity_trackers(level, id, &play::set_entity_link(id, 0));
        }
        self.leashee_removed(level, unleashed.holder);
    }

    pub(in crate::game) fn drop_leash(
        &mut self,
        level: usize,
        id: i32,
        packet: bool,
        lead: bool,
    ) -> bool {
        let unleashed = self.entities[level]
            .get_mut(id)
            .and_then(|entity| leash::drop_leash(entity, packet, lead));
        if let Some(unleashed) = unleashed {
            self.unleashed(level, id, unleashed);
        }
        unleashed.is_some()
    }

    pub(in crate::game) fn leash_to(&mut self, level: usize, id: i32, holder: i32) {
        let Some(anchor) = self.anchor_of(level, holder) else {
            return;
        };
        let Some(entity) = self.entities[level].get_mut(id) else {
            return;
        };
        let previous = leash::attach(entity, holder, anchor);
        if let Some(previous) = previous {
            self.leashee_removed(level, previous);
        }
        self.send_to_entity_trackers(level, id, &play::set_entity_link(id, holder));
        self.stop_entity_riding(level, id);
    }

    pub(in crate::game) fn leashed_to(
        &self,
        level: usize,
        holder: i32,
        center: [f64; 3],
    ) -> Vec<i32> {
        let half = AREA / 2.0;
        let area = Aabb::new(
            center.map(|axis| axis - half),
            center.map(|axis| axis + half),
        );
        self.entities[level]
            .search(&area)
            .into_iter()
            .filter(|id| {
                self.entities[level]
                    .get(*id)
                    .is_some_and(|entity| leash::leashed_to(entity, holder))
            })
            .collect()
    }

    pub(in crate::game) fn holder_center(&self, level: usize, holder: i32) -> Option<[f64; 3]> {
        if let Some(entity) = self.entities[level].get(holder) {
            return Some(entity.bounding_box().center());
        }
        let (_, player) = self
            .in_game()
            .find(|(_, player)| player.level_index() == level && player.entity_id() == holder)?;
        Some(player.bounding_box(&self.shared).center())
    }

    pub(in crate::game) fn restore_leash(&mut self, level: usize, id: i32) {
        let Some(entity) = self.entities[level].get(id) else {
            return;
        };
        let Some(anchor) = entity.leash.and_then(|leash| leash.delayed()) else {
            return;
        };
        let ticks = entity.tick_count + 1;
        let holder = match anchor {
            Anchor::Uuid(uuid) => self.entity_id_with_uuid(level, uuid),
            Anchor::Knot(pos) => Some(self.get_or_create_knot(level, pos)),
        };
        if let Some(holder) = holder {
            self.leash_to(level, id, holder);
            return;
        }
        if ticks > RESTORE_GRACE
            && let Some(entity) = self.entities[level].get_mut(id)
        {
            let position = entity.body.position;
            entity.leash = None;
            self.spawn_at_location(level, stack_of(LEAD), position);
        }
    }

    pub(in crate::game) fn get_or_create_knot(&mut self, level: usize, pos: [i32; 3]) -> i32 {
        match self.knot_at(level, pos) {
            Some(knot) => knot,
            None => self.create_knot(level, pos),
        }
    }

    pub(in crate::game) fn knot_at(&self, level: usize, pos: [i32; 3]) -> Option<i32> {
        let area = Aabb::new(
            pos.map(|axis| f64::from(axis) - 1.0),
            pos.map(|axis| f64::from(axis) + 1.0),
        );
        self.entities[level]
            .search(&area)
            .into_iter()
            .find(|id| self.entities[level].get(*id).and_then(knot_pos) == Some(pos))
    }

    pub(in crate::game) fn create_knot(&mut self, level: usize, pos: [i32; 3]) -> i32 {
        let id = self.shared.next_entity_id();
        let mut knot = create_entity(knot_kind(), id).expect("leash knots are entities");
        place_knot(&mut knot, pos);
        self.spawn_entity(level, knot);
        id
    }

    fn leashee_removed(&mut self, level: usize, holder: i32) {
        let Some(center) = self.entities[level]
            .get(holder)
            .filter(|entity| knot_pos(entity).is_some())
            .map(|entity| entity.bounding_box().center())
        else {
            return;
        };
        if self.leashed_to(level, holder, center).is_empty() {
            self.discard_entity(level, holder);
        }
    }

    fn entity_id_with_uuid(&self, level: usize, uuid: u128) -> Option<i32> {
        if let Some(id) = self.entities[level].entity_with_uuid(uuid) {
            return Some(id);
        }
        self.in_game()
            .find(|(_, player)| player.level_index() == level && player.uuid() == uuid)
            .map(|(_, player)| player.entity_id())
    }

    fn anchor_of(&self, level: usize, holder: i32) -> Option<Anchor> {
        if let Some(pos) = self.entities[level].get(holder).and_then(knot_pos) {
            return Some(Anchor::Knot(pos));
        }
        if let Some(entity) = self.entities[level].get(holder) {
            return Some(Anchor::Uuid(entity.uuid));
        }
        self.in_game()
            .find(|(_, player)| player.entity_id() == holder)
            .map(|(_, player)| Anchor::Uuid(player.uuid()))
    }
}
