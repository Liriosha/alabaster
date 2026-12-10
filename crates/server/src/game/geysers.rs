use calcite_data::{Direction, tags};
use calcite_physics::CollisionContext;

use super::Game;
use super::commands::Target;
use super::entities::Behavior;
use super::entities::Member;
use super::entities::boat;
use super::play::{EffectInstance, effect_id};
use crate::physics::Aabb;
use crate::world::Level;
use crate::world::blocks::Pos;
use crate::world::interaction::block_center;
use crate::world::potent_sulfur::{Geyser, GeyserLaunch};

const NAUSEA: &str = "minecraft:nausea";
const NAUSEA_TICKS: i32 = 80;
const GAS_SPREAD: f64 = 2.5;
const GAS_REACH_SQUARED: f64 = 9.0;
const LAUNCH_SPEED: f64 = 0.2f32 as f64;
const BASE_LAUNCH_LIMIT: f64 = 0.3f32 as f64;
const LAUNCH_LIMIT_PER_WATER: f64 = 0.1;
const FALL_LIMIT: f64 = 1.0;
const FALLING_FAST: f64 = -0.5;
const ENTITY_TAGS: &str = "minecraft:entity_type";
const NOT_AFFECTED: &str = "minecraft:not_affected_by_geysers";

impl Game {
    pub(in crate::game) fn geyser(&mut self, level: usize, geyser: Geyser) {
        match geyser {
            Geyser::Gas(source) => self.noxious_gas(level, source),
            Geyser::Launch(launch) => self.launch_from_geyser(level, &launch),
        }
    }

    fn noxious_gas(&mut self, level: usize, source: Pos) {
        let [x, y, z] = source.map(f64::from);
        let area = Aabb {
            min: [x - GAS_SPREAD, y, z - GAS_SPREAD],
            max: [x + 1.0 + GAS_SPREAD, y + 1.0, z + 1.0 + GAS_SPREAD],
        };
        let Some(effect) = effect_id(NAUSEA) else {
            return;
        };
        for member in self.gassed_living(level, &area) {
            let Some(view) = self.view(Target::of(level, member)) else {
                continue;
            };
            let eye = view.anchor_position(&self.shared, true);
            if reached_by_gas(&self.shared.world.levels[level], source, eye) {
                self.add_member_effect(
                    level,
                    member,
                    EffectInstance::new(effect, NAUSEA_TICKS, 0, true, true),
                    None,
                );
            }
        }
    }

    fn gassed_living(&self, level: usize, area: &Aabb) -> Vec<Member> {
        self.entities[level]
            .members_near(area)
            .into_iter()
            .filter(|member| match *member {
                Member::Player(connection) => self.player(connection).is_some_and(|player| {
                    !player.is_spectator()
                        && player.is_alive()
                        && player.bounding_box(&self.shared).intersects(area)
                }),
                Member::Entity(id) => self.entities[level].get(id).is_some_and(|entity| {
                    matches!(entity.behavior, Behavior::Mob(_))
                        && entity.is_alive()
                        && entity.bounding_box().intersects(area)
                }),
            })
            .collect()
    }

    fn launch_from_geyser(&mut self, level: usize, launch: &GeyserLaunch) {
        let [x, y, z] = launch.min.map(f64::from);
        let reach = f64::from(launch.height - 1);
        let (bottom, top) = if reach < 0.0 {
            (y + reach, y + 1.0)
        } else {
            (y, y + 1.0 + reach)
        };
        let area = Aabb {
            min: [x, bottom, z],
            max: [x + 1.0, top, z + 1.0],
        };
        let limit = BASE_LAUNCH_LIMIT + f64::from(launch.water_blocks) * LAUNCH_LIMIT_PER_WATER;
        for member in self.entities[level].members_near(&area) {
            let id = match member {
                Member::Player(connection) => {
                    if let Some(player) = self
                        .player_mut(connection)
                        .filter(|player| !player.is_spectator() && player.is_alive())
                    {
                        player.lift_in_geyser(limit, LAUNCH_SPEED);
                    }
                    continue;
                }
                Member::Entity(id) => id,
            };
            let Some(entity) = self.entities[level]
                .get_mut(id)
                .filter(|entity| entity.is_alive() && entity.bounding_box().intersects(&area))
            else {
                continue;
            };
            if entity.body.delta[1] > FALLING_FAST && entity.body.fall_distance > FALL_LIMIT {
                entity.body.fall_distance = FALL_LIMIT;
            }
            let controlled = boat::state(entity).is_some_and(|boat| boat.controlled);
            let immune = tags()
                .get(ENTITY_TAGS, NOT_AFFECTED)
                .is_some_and(|types| types.contains(&(entity.kind as u32)));
            if !controlled && entity.vehicle.is_none() && !immune && entity.body.delta[1] < limit {
                entity.body.delta[1] += LAUNCH_SPEED;
            }
        }
    }
}

fn reached_by_gas(level: &Level, source: Pos, eye: [f64; 3]) -> bool {
    let pos = eye.map(|axis| axis.floor() as i32);
    let context = CollisionContext::Position {
        y: f64::from(pos[1] - 1),
    };
    if !level.geyser_passable(level.block(pos), pos, &context) {
        return false;
    }
    let center = block_center(source);
    let distance: f64 = (0..3).map(|axis| (eye[axis] - center[axis]).powi(2)).sum();
    if distance > GAS_REACH_SQUARED {
        return false;
    }
    let below_source = block_center(Direction::Down.relative(source));
    let below = [eye[0], eye[1] - 1.0, eye[2]];
    let below_block = below.map(|axis| axis.floor() as i32);
    level.block(below_block).fluid().is_water_source()
        && level.clip_colliders(below_source, below).miss
}
