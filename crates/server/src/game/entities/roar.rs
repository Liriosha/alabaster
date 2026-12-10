use calcite_data::GameEvent;
use calcite_data::damage_type_ids::MOB_ATTACK;
use calcite_data::game_rule_ids::MOB_GRIEFING;

use super::pushing::{Crowd, shove};
use super::vibrations::vibration_source;
use super::{Member, mob};
use crate::game::Game;
use crate::game::play::DamageSource;
use crate::physics::Aabb;
use crate::world::game_events::Context;

const ROAR_REACH: f64 = 4.0;
const ROAR_DAMAGE: f32 = 6.0;
const SHOVE: f64 = 4.0;
const SHOVE_LIFT: f64 = 0.2;
const MIN_SPREAD: f64 = 0.001;
const ENTITY_ACTION: &str = "minecraft:entity_action";
const ARMOR_STAND: &str = "minecraft:armor_stand";

fn strong_knockback(origin: [f64; 3], position: [f64; 3]) -> [f64; 3] {
    let [xd, zd] = [position[0] - origin[0], position[2] - origin[2]];
    let spread = (xd * xd + zd * zd).max(MIN_SPREAD);
    [xd / spread * SHOVE, SHOVE_LIFT, zd / spread * SHOVE]
}

struct Roared {
    member: Member,
    illager: bool,
}

impl Game {
    fn roared_at(&self, level: usize, area: &Aabb, griefing: bool) -> Vec<Roared> {
        let store = &self.entities[level];
        store
            .members_near(area)
            .into_iter()
            .filter_map(|member| match member {
                Member::Player(connection) => self
                    .player(connection)
                    .filter(|player| {
                        player.is_alive()
                            && !player.is_spectator()
                            && player.bounding_box(&self.shared).intersects(area)
                    })
                    .map(|_| Roared {
                        member,
                        illager: false,
                    }),
                Member::Entity(id) => store
                    .get(id)
                    .filter(|entity| {
                        mob::state(entity).is_some()
                            && super::flying::alive(entity)
                            && entity.bounding_box().intersects(area)
                    })
                    .filter(|entity| {
                        !mob::is_ravager(entity)
                            && (griefing || entity.definition().name != ARMOR_STAND)
                    })
                    .map(|entity| Roared {
                        member,
                        illager: mob::is_illager(entity),
                    }),
            })
            .collect()
    }

    pub(super) fn ravager_blocked(&mut self, level: usize, ravager: i32, defender: i32) {
        let Some(Some(stunned)) = self.affect_mob(level, ravager, |entity, _, effects| {
            mob::ravager_blocked(entity, effects)
        }) else {
            return;
        };
        let players = self.player_pushees(level);
        let crowd = Crowd {
            store: &self.entities[level],
            players: &players,
            board: &self.scoreboard,
            world: &self.shared.world,
            level,
        };
        let (Some(pushed), Some(pusher)) = (crowd.pushee(defender), crowd.pushee(ravager)) else {
            return;
        };
        if stunned {
            let [on_defender, on_ravager] = shove(&pushed, &pusher);
            for (id, impulse) in [(defender, on_defender), (ravager, on_ravager)] {
                if let Some(impulse) = impulse {
                    self.push_member(level, id, impulse);
                }
            }
        } else {
            self.push_member(
                level,
                defender,
                strong_knockback(pusher.position, pushed.position),
            );
        }
        self.sync_member_velocity(level, defender);
    }

    pub(super) fn ravager_roar(&mut self, level: usize, ravager: i32) {
        let Some((area, origin)) = self.entities[level]
            .get(ravager)
            .filter(|entity| super::flying::alive(entity))
            .map(|entity| {
                (
                    entity.bounding_box().inflate([ROAR_REACH; 3]),
                    entity.body.position,
                )
            })
        else {
            return;
        };
        let Some(culprit) = self.mob_culprit(level, ravager) else {
            return;
        };
        let source = DamageSource {
            kind: MOB_ATTACK.get(),
            causing: Some(culprit.clone()),
            direct: Some(culprit),
            position: None,
            projectile_motion: None,
            burning_arrow: None,
        };
        let griefing = self.shared.world.rules.boolean(MOB_GRIEFING);
        for roared in self.roared_at(level, &area, griefing) {
            if !roared.illager {
                self.hurt_member(level, roared.member, &source, ROAR_DAMAGE);
            }
            if let Member::Entity(id) = roared.member
                && let Some(entity) = self.entities[level].get_mut(id)
            {
                entity
                    .body
                    .push(strong_knockback(origin, entity.body.position));
            }
        }
        let source = self.entities[level].get(ravager).map(vibration_source);
        self.shared.world.levels[level].game_event(
            GameEvent::named(ENTITY_ACTION),
            origin,
            Context::of(source, None),
        );
        self.send_to_entity_trackers(
            level,
            ravager,
            &calcite_protocol::play::entity_event(ravager, mob::RAVAGER_ROAR_EVENT),
        );
    }
}
