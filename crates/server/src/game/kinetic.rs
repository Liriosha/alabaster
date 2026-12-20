use calcite_data::attribute_ids::ATTACK_DAMAGE;
use calcite_data::tags;
use calcite_items::{ItemStack, KineticCondition};

use super::Game;
use super::entities::{Behavior, Effect, Member, mob};
use super::play::body::view_vector;
use super::play::item_use::{KineticEnemies, KineticTick};
use super::stabbing::Thrust;
use crate::messages::ConnectionId;
use calcite_protocol::play;

const TICKS_PER_SECOND: f64 = 20.0;
const PLAYER_FACTOR: f64 = 1.0;
const MOB_FACTOR: f64 = 0.2_f32 as f64;
const ATTACK_EVENT: u8 = 2;
const ENTITY_TAGS: &str = "minecraft:entity_type";
const UNDISMOUNTABLE: &str = "minecraft:cannot_be_dismounted_by_item_usage";

struct Charger {
    weapon: ItemStack,
    look: [f64; 3],
    factor: f64,
    base_damage: f64,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn holds(
    condition: Option<KineticCondition>,
    ticks_used: i32,
    (attacker, relative): (f64, f64),
    factor: f64,
) -> bool {
    condition.is_some_and(|condition| condition.test(ticks_used, attacker, relative, factor))
}

impl Game {
    pub(super) fn kinetic_charge(&mut self, origin: ConnectionId) {
        let Some(player) = self.player_mut(origin) else {
            return;
        };
        let Some(tick) = player.take_kinetic_tick() else {
            return;
        };
        let level = player.level_index();
        self.damage_entities(level, Member::Player(origin), tick);
    }

    pub(in crate::game) fn mob_kinetic_charge(&mut self, level: usize, id: i32, tick: KineticTick) {
        self.damage_entities(level, Member::Entity(id), tick);
    }

    fn charger(&self, level: usize, jabber: Member, tick: KineticTick) -> Option<Charger> {
        match jabber {
            Member::Player(origin) => {
                let player = self.player(origin)?;
                let [y_rot, x_rot] = player.rotation();
                Some(Charger {
                    weapon: player.held_by_slot(tick.slot),
                    look: view_vector(x_rot, y_rot),
                    factor: PLAYER_FACTOR,
                    base_damage: player.base_attack_damage(),
                })
            }
            Member::Entity(id) => {
                let entity = self.entities[level].get(id)?;
                let mob = mob::state(entity)?;
                let [y_rot, x_rot] = entity.body.rotation;
                let weapon = mob.equipment.get(tick.slot).cloned()?;
                Some(Charger {
                    weapon,
                    look: view_vector(x_rot, y_rot),
                    factor: MOB_FACTOR,
                    base_damage: mob.living.attributes.base(ATTACK_DAMAGE),
                })
            }
        }
    }

    fn kinetic_enemies_mut(&mut self, level: usize, jabber: Member) -> Option<&mut KineticEnemies> {
        match jabber {
            Member::Player(origin) => self.player_mut(origin)?.kinetic_enemies_mut(),
            Member::Entity(id) => mob::state_mut(self.entities[level].get_mut(id)?)?
                .living
                .using
                .as_mut()?
                .enemies
                .as_mut(),
        }
    }

    fn damage_entities(&mut self, level: usize, jabber: Member, tick: KineticTick) {
        let Some(charger) = self.charger(level, jabber, tick) else {
            return;
        };
        let Some(kinetic) = charger.weapon.kinetic_weapon() else {
            return;
        };
        if tick.ticks_used < kinetic.delay_ticks {
            return;
        }
        let ticks_used = tick.ticks_used - kinetic.delay_ticks;
        let attacker = dot(charger.look, self.kinetic_motion(level, jabber));
        let lance = match jabber {
            Member::Player(origin) => self.player_lance(origin, &charger.weapon),
            Member::Entity(id) => self.mob_lance(level, id, &charger.weapon),
        };
        let targets = lance.map_or_else(Vec::new, |lance| self.lance_targets(&lance));
        let mut affected = false;
        for target in targets {
            let target = match target {
                Member::Entity(id) => {
                    Member::Entity(self.entities[level].part_owner(id).unwrap_or(id))
                }
                player => player,
            };
            let now = self.shared.world.levels[level].game_time();
            let living = self.is_living(level, target);
            let enemies = self.kinetic_enemies_mut(level, jabber);
            if enemies.as_ref().is_some_and(|enemies| {
                enemies.was_recently_stabbed(target, kinetic.contact_cooldown_ticks, now)
            }) {
                continue;
            }
            if let Some(enemies) = enemies {
                enemies.remember(target, living, now);
            }
            let relative =
                (attacker - dot(charger.look, self.kinetic_motion(level, target))).max(0.0);
            let speeds = (attacker, relative);
            let dismounts = holds(kinetic.dismount, ticks_used, speeds, charger.factor);
            let knocks_back = holds(kinetic.knockback, ticks_used, speeds, charger.factor);
            let damages = holds(kinetic.damage, ticks_used, speeds, charger.factor);
            if dismounts || knocks_back || damages {
                let damage = charger.base_damage as f32
                    + (relative * f64::from(kinetic.damage_multiplier)).floor() as i32 as f32;
                let thrust = Thrust {
                    weapon: &charger.weapon,
                    slot: tick.slot,
                    base_damage: damage,
                    damages,
                    knocks_back,
                    dismounts,
                };
                affected |= match jabber {
                    Member::Player(origin) => self.stab_attack(origin, target, &thrust),
                    Member::Entity(id) => self.mob_stab_attack(level, id, target, &thrust),
                };
            }
        }
        if affected {
            self.announce_stab(level, jabber);
        }
    }

    fn announce_stab(&mut self, level: usize, jabber: Member) {
        let origin = match jabber {
            Member::Player(origin) => origin,
            Member::Entity(id) => {
                let Some(position) = self.entities[level]
                    .get(id)
                    .map(|entity| entity.body.position)
                else {
                    return;
                };
                self.apply_entity_effects(
                    level,
                    id,
                    position,
                    vec![Effect::ToTrackers(play::entity_event(id, ATTACK_EVENT))],
                );
                return;
            }
        };
        let Some(id) = self.player(origin).map(|player| player.entity_id()) else {
            return;
        };
        self.to_trackers_and_self(origin, &play::entity_event(id, ATTACK_EVENT));
        let mut others = Vec::new();
        self.with_arena(origin, &mut others, |player, arena| {
            player.trigger_spear_mobs(arena)
        });
        self.broadcast_from(origin, &others);
    }

    pub(in crate::game) fn is_living(&self, level: usize, target: Member) -> bool {
        match target {
            Member::Player(_) => true,
            Member::Entity(id) => self.entities[level]
                .get(id)
                .is_some_and(|entity| matches!(entity.behavior, Behavior::Mob(_))),
        }
    }

    fn kinetic_motion(&self, level: usize, member: Member) -> [f64; 3] {
        let speed = match member {
            Member::Player(connection) => self.player_known_speed(connection),
            Member::Entity(id) => {
                let store = &self.entities[level];
                let root = store
                    .get(id)
                    .and_then(|entity| entity.vehicle)
                    .map_or(id, |vehicle| store.root_vehicle(vehicle));
                self.entity_known_speed(level, root)
            }
        };
        speed.map(|axis| axis * TICKS_PER_SECOND)
    }

    pub(in crate::game) fn player_known_speed(&self, connection: ConnectionId) -> [f64; 3] {
        let Some(player) = self.player(connection) else {
            return [0.0; 3];
        };
        let level = player.level_index();
        match player.uncontrolled_vehicle(&self.entities[level]) {
            Some((vehicle, _)) => self.entity_known_speed(level, vehicle),
            None => player.own_known_movement(),
        }
    }

    fn entity_known_speed(&self, level: usize, id: i32) -> [f64; 3] {
        let Some(entity) = self.entities[level].get(id) else {
            return [0.0; 3];
        };
        match self.player_controller(level, id) {
            Some(connection) if !entity.removed => self.player_known_speed(connection),
            _ => entity.last_known_speed,
        }
    }

    pub(super) fn member_position(&self, level: usize, member: Member) -> Option<[f64; 3]> {
        match member {
            Member::Player(connection) => self.player(connection).map(|player| player.position()),
            Member::Entity(id) => self.entities[level]
                .get(id)
                .map(|entity| entity.body.position),
        }
    }

    pub(super) fn dismount_stabbed(&mut self, level: usize, target: Member) -> bool {
        match target {
            Member::Player(connection) => {
                if self
                    .player(connection)
                    .and_then(|player| player.vehicle())
                    .is_none()
                {
                    return false;
                }
                self.stop_player_riding(connection);
                true
            }
            Member::Entity(id) => {
                let Some(entity) = self.entities[level].get(id) else {
                    return false;
                };
                let undismountable = tags()
                    .get(ENTITY_TAGS, UNDISMOUNTABLE)
                    .is_some_and(|types| types.contains(&(entity.kind as u32)));
                let Some(vehicle) = entity.vehicle.filter(|_| !undismountable) else {
                    return false;
                };
                self.dismount_entity(level, id, vehicle);
                true
            }
        }
    }
}
