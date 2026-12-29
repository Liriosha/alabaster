use calcite_ai::brain::mobs::warden::{SonicBoomShot, set_attack_target};
use calcite_data::damage_type_ids::SONIC_BOOM;

use super::members::Member;
use super::mob::{self, WardenAct, WardenSurroundings};
use crate::game::Game;
use crate::game::play::DamageSource;
use crate::world::game_events::Posted;

const DARKNESS_RADIUS: f64 = 20.0;
const STRUCK_ANGER: i32 = 100;
const CLOSE_ATTACKER: f64 = 5.0;
const SONIC_BOOM_DAMAGE: f32 = 10.0;
const HORIZONTAL_KNOCKBACK: f64 = 2.5;
const VERTICAL_KNOCKBACK: f64 = 0.5;

fn closer_than(from: [f64; 3], to: [f64; 3], distance: f64) -> bool {
    (0..3)
        .map(|axis| (from[axis] - to[axis]).powi(2))
        .sum::<f64>()
        < distance * distance
}

impl Game {
    pub(super) fn warden_heard(&mut self, level: usize, id: i32, posted: &Posted) {
        let players = self.player_glimpses(level);
        let Some(mut warden) = self.entities[level].take(id) else {
            return;
        };
        let around = WardenSurroundings {
            store: &self.entities[level],
            players: &players,
            world: &self.shared.world,
            level,
            warden: warden.uuid,
        };
        let avoided = mob::warden_hear(&mut warden, &around, posted);
        self.entities[level].restore(warden);
        if let Some(player) = avoided {
            self.avoided_vibration(player);
        }
    }

    pub(super) fn warden_act(&mut self, level: usize, id: i32, act: WardenAct) {
        match act {
            WardenAct::Struck {
                attacker,
                living,
                direct,
            } => self.warden_struck(
                level,
                id,
                attacker,
                living && (direct || self.attacker_close(level, id, attacker)),
            ),
            WardenAct::Boom(shot) => self.sonic_boom(level, id, &shot),
            WardenAct::Darkness => {
                if let Some((center, uuid)) = self.entities[level]
                    .get(id)
                    .map(|warden| (warden.body.position, warden.uuid))
                {
                    let facts = self.loot_facts(crate::game::commands::Target::Entity(level, id));
                    self.apply_darkness(
                        level,
                        center,
                        DARKNESS_RADIUS,
                        facts.map(|facts| (uuid, facts)),
                    );
                }
            }
            WardenAct::Unride => {
                if let Some(vehicle) = self.entities[level]
                    .get(id)
                    .and_then(|warden| warden.vehicle)
                {
                    self.dismount_entity(level, id, vehicle);
                }
            }
        }
    }

    fn attacker_close(&self, level: usize, id: i32, attacker: Option<i32>) -> bool {
        let Some(attacker) = attacker else {
            return false;
        };
        let Some(warden) = self.entities[level].get(id) else {
            return false;
        };
        let member = self.entities[level]
            .player_connection(attacker)
            .map_or(Member::Entity(attacker), Member::Player);
        self.member_position(level, member)
            .is_some_and(|position| closer_than(warden.body.position, position, CLOSE_ATTACKER))
    }

    fn warden_struck(
        &mut self,
        level: usize,
        id: i32,
        attacker: Option<i32>,
        targets_attacker: bool,
    ) {
        let players = self.player_glimpses(level);
        let Some(mut warden) = self.entities[level].take(id) else {
            return;
        };
        let around = WardenSurroundings {
            store: &self.entities[level],
            players: &players,
            world: &self.shared.world,
            level,
            warden: warden.uuid,
        };
        if let Some(mut wrath) = mob::warden_wrath_of(&mut warden, around) {
            wrath.increase_anger_at(attacker, STRUCK_ANGER, false);
            if wrath.attack_target().is_none()
                && targets_attacker
                && let Some(attacker) = attacker
            {
                set_attack_target(wrath.memories, attacker);
            }
        }
        self.entities[level].restore(warden);
    }

    fn sonic_boom(&mut self, level: usize, id: i32, shot: &SonicBoomShot) {
        let Some(culprit) = self.mob_culprit(level, id) else {
            return;
        };
        let source = DamageSource {
            kind: SONIC_BOOM.get(),
            causing: Some(culprit.clone()),
            direct: Some(culprit),
            position: None,
            projectile_motion: None,
            burning_arrow: None,
        };
        let member = self.entities[level]
            .player_connection(shot.target)
            .map_or(Member::Entity(shot.target), Member::Player);
        if !self.hurt_member(level, member, &source, SONIC_BOOM_DAMAGE) {
            return;
        }
        let kept = 1.0 - self.knockback_resistance_of(level, shot.target);
        let (horizontal, vertical) = (HORIZONTAL_KNOCKBACK * kept, VERTICAL_KNOCKBACK * kept);
        let [x, y, z] = shot.normal;
        self.push_member(
            level,
            shot.target,
            [x * horizontal, y * vertical, z * horizontal],
        );
    }
}
