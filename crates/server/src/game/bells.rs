use calcite_ai::brain::keys::HEARD_BELL_TIME;

use super::Game;
use super::entities::{Member, mob};
use super::play::{EffectInstance, effect_id};
use crate::physics::Aabb;
use crate::world::bell::BellCall;
use crate::world::blocks::Pos;

const GLOWING: &str = "minecraft:glowing";
const GLOW_TICKS: i32 = 60;
const SEARCH_INTERVAL: i64 = 60;
const SEARCH_RADIUS: f64 = 48.0;
const HEAR_RADIUS: f64 = 32.0;
const HIGHLIGHT_RADIUS: f64 = 48.0;

fn closer_to_center_than(pos: Pos, position: [f64; 3], distance: f64) -> bool {
    let sqr: f64 = (0..3)
        .map(|axis| (f64::from(pos[axis]) + 0.5 - position[axis]).powi(2))
        .sum();
    sqr < distance * distance
}

impl Game {
    pub(in crate::game) fn bell_call(&mut self, level: usize, call: BellCall) {
        match call {
            BellCall::Rang(pos) => self.update_bell_listeners(level, pos),
            BellCall::Listen(pos) => {
                if self.bell_hears_raiders(level, pos) {
                    self.shared.world.levels[level].resonate_bell(pos);
                    self.send_level_events(level);
                }
            }
            BellCall::Glow(pos) => self.make_raiders_glow(level, pos),
        }
    }

    fn update_bell_listeners(&mut self, level: usize, pos: Pos) {
        let time = self.shared.world.levels[level].game_time();
        let stale = self.shared.world.levels[level]
            .bell_mut(pos)
            .is_some_and(|bell| time > bell.last_ring + SEARCH_INTERVAL || bell.nearby.is_none());
        if stale {
            let [x, y, z] = pos.map(f64::from);
            let area = Aabb {
                min: [x - SEARCH_RADIUS, y - SEARCH_RADIUS, z - SEARCH_RADIUS],
                max: [
                    x + 1.0 + SEARCH_RADIUS,
                    y + 1.0 + SEARCH_RADIUS,
                    z + 1.0 + SEARCH_RADIUS,
                ],
            };
            let store = &self.entities[level];
            let nearby: Vec<i32> = store
                .search(&area)
                .into_iter()
                .filter(|&id| store.get(id).and_then(mob::state).is_some())
                .collect();
            if let Some(bell) = self.shared.world.levels[level].bell_mut(pos) {
                bell.last_ring = time;
                bell.nearby = Some(nearby);
            }
        }
        for id in self.bell_listeners(level, pos) {
            if let Some(entity) = self.entities[level].get_mut(id)
                && !entity.removed
                && mob::health(&entity.data) > 0.0
                && closer_to_center_than(pos, entity.body.position, HEAR_RADIUS)
                && let Some(thinker) =
                    mob::state_mut(entity).and_then(|mob| mob.thinker.as_deref_mut())
            {
                thinker.mind.memories.set(HEARD_BELL_TIME, time);
            }
        }
    }

    fn bell_listeners(&mut self, level: usize, pos: Pos) -> Vec<i32> {
        self.shared.world.levels[level]
            .bell_mut(pos)
            .and_then(|bell| bell.nearby.clone())
            .unwrap_or_default()
    }

    fn raiders_near_bell(&mut self, level: usize, pos: Pos, radius: f64) -> Vec<i32> {
        let listeners = self.bell_listeners(level, pos);
        let store = &self.entities[level];
        listeners
            .into_iter()
            .filter(|&id| {
                store.get(id).is_some_and(|entity| {
                    !entity.removed
                        && mob::health(&entity.data) > 0.0
                        && closer_to_center_than(pos, entity.body.position, radius)
                        && mob::is_raider(entity)
                })
            })
            .collect()
    }

    fn bell_hears_raiders(&mut self, level: usize, pos: Pos) -> bool {
        !self.raiders_near_bell(level, pos, HEAR_RADIUS).is_empty()
    }

    fn make_raiders_glow(&mut self, level: usize, pos: Pos) {
        let Some(glowing) = effect_id(GLOWING) else {
            return;
        };
        for id in self.raiders_near_bell(level, pos, HIGHLIGHT_RADIUS) {
            self.add_member_effect(
                level,
                Member::Entity(id),
                EffectInstance::new(glowing, GLOW_TICKS, 0, false, true),
                None,
            );
        }
    }
}
