use crate::combat::{CombatTargeting, CombatView, Combatant};
use crate::controls::Controlled;
use crate::mob::{Glimpse, MobView, PlayerGlimpse};
use crate::targeting::Targeting;

use super::by_mob::ByMob;
use super::keys::{
    ATTACK_TARGET, HURT_BY, HURT_BY_ENTITY, NEAREST_LIVING_ENTITIES, NEAREST_PLAYERS,
    NEAREST_VISIBLE_ADULT, NEAREST_VISIBLE_ATTACKABLE_PLAYER, NEAREST_VISIBLE_ATTACKABLE_PLAYERS,
    NEAREST_VISIBLE_LIVING_ENTITIES, NEAREST_VISIBLE_PLAYER, NEAREST_VISIBLE_WANTED_ITEM,
    TEMPTING_PLAYER,
};
use super::kinds::MemoryKind;
use super::memory::{Entities, EntityRef, Memory, VisibleEntities};
use super::sensor::Sensor;
use super::view::{BrainMob, Living, targetable, visible_closest, visible_closest_of_kind};

fn by_distance(origin: [f64; 3], positions: &mut [(i32, [f64; 3])]) {
    let distance = |[x, y, z]: [f64; 3]| {
        let (xd, yd, zd) = (origin[0] - x, origin[1] - y, origin[2] - z);
        xd * xd + yd * yd + zd * zd
    };
    positions.sort_by(|left, right| distance(left.1).total_cmp(&distance(right.1)));
}

pub struct NearestLivingEntitySensor;

impl<C: BrainMob> Sensor<C> for NearestLivingEntitySensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::Mobs, MemoryKind::VisibleMobs]
    }

    fn sense(&mut self, mob: &mut C) {
        let range = CombatView::follow_range(mob);
        let mut found: Vec<(i32, [f64; 3])> = mob
            .living_near(range)
            .into_iter()
            .filter_map(|id| Some((id, mob.position_of(id)?)))
            .collect();
        by_distance(mob.body().position(), &mut found);
        let ids: Vec<i32> = found.into_iter().map(|(id, _)| id).collect();
        mob.memories_mut()
            .set(NEAREST_LIVING_ENTITIES, Entities(ids.clone()));
        mob.memories_mut()
            .set(NEAREST_VISIBLE_LIVING_ENTITIES, VisibleEntities::new(ids));
    }
}

pub fn attackable<C: BrainMob>(mob: &mut C, target: &Combatant) -> bool {
    let attacking = mob
        .memories()
        .is_value(ATTACK_TARGET, &EntityRef(target.glimpse.id));
    let mut conditions = CombatTargeting::new().range(mob.sensor_range());
    if attacking {
        conditions = conditions.ignore_invisibility_testing();
    }
    conditions.test(mob, target, |_| true)
}

pub fn attackable_ignoring_line_of_sight<C: BrainMob>(mob: &mut C, target: &Combatant) -> bool {
    let attacking = mob
        .memories()
        .is_value(ATTACK_TARGET, &EntityRef(target.glimpse.id));
    attack_conditions_ignoring_line_of_sight(mob, attacking).test(mob, target, |_| true)
}

pub fn attack_conditions_ignoring_line_of_sight<C: BrainMob>(
    mob: &C,
    attacking: bool,
) -> CombatTargeting {
    let conditions = CombatTargeting::new()
        .range(mob.sensor_range())
        .ignore_line_of_sight();
    if attacking {
        conditions.ignore_invisibility_testing()
    } else {
        conditions
    }
}

pub struct PlayerSensor;

impl<C: BrainMob> Sensor<C> for PlayerSensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![
            MemoryKind::NearestPlayers,
            MemoryKind::NearestVisiblePlayer,
            MemoryKind::NearestVisibleTargetablePlayer,
            MemoryKind::NearestVisibleTargetablePlayers,
        ]
    }

    fn sense(&mut self, mob: &mut C) {
        let range = CombatView::follow_range(mob);
        let origin = mob.body().position();
        let mut players: Vec<PlayerGlimpse> = mob
            .players()
            .iter()
            .filter(|player| {
                !player.spectator && player.glimpse.distance_to_sqr(origin) < range * range
            })
            .copied()
            .collect();
        players.sort_by(|left, right| {
            left.glimpse
                .distance_to_sqr(origin)
                .total_cmp(&right.glimpse.distance_to_sqr(origin))
        });
        mob.memories_mut().set(
            NEAREST_PLAYERS,
            Entities(players.iter().map(|player| player.glimpse.id).collect()),
        );
        let visible: Vec<PlayerGlimpse> = players
            .into_iter()
            .filter(|player| {
                mob.living(player.glimpse.id)
                    .is_some_and(|living| targetable(mob, &living))
            })
            .collect();
        mob.memories_mut().set_or_erase(
            NEAREST_VISIBLE_PLAYER,
            visible.first().map(|player| EntityRef(player.glimpse.id)),
        );
        let attackable: Vec<i32> = visible
            .iter()
            .filter(|player| attackable(mob, &Combatant::of_player(player)))
            .map(|player| player.glimpse.id)
            .collect();
        mob.memories_mut().set_or_erase(
            NEAREST_VISIBLE_ATTACKABLE_PLAYER,
            attackable.first().map(|id| EntityRef(*id)),
        );
        mob.memories_mut()
            .set(NEAREST_VISIBLE_ATTACKABLE_PLAYERS, Entities(attackable));
    }
}

pub struct HurtBySensor;

impl<C: BrainMob> Sensor<C> for HurtBySensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::HurtBy, MemoryKind::HurtByEntity]
    }

    fn sense(&mut self, mob: &mut C) {
        match mob.last_damage() {
            Some(hurt) => {
                mob.memories_mut().set(HURT_BY, hurt);
                if let Some(attacker) = hurt.attacker {
                    mob.memories_mut().set(HURT_BY_ENTITY, EntityRef(attacker));
                }
            }
            None => mob.memories_mut().erase(MemoryKind::HurtBy),
        }
        if let Some(EntityRef(attacker)) = mob.memories().get_copy(HURT_BY_ENTITY)
            && mob
                .living(attacker)
                .is_none_or(|living| !living.glimpse.alive)
        {
            mob.memories_mut().erase(MemoryKind::HurtByEntity);
        }
    }
}

pub struct DummySensor;

impl<C: BrainMob> Sensor<C> for DummySensor {
    fn requires(&self) -> Vec<MemoryKind> {
        Vec::new()
    }

    fn sense(&mut self, _mob: &mut C) {}
}

pub struct TemptingSensor;

impl<C: BrainMob> Sensor<C> for TemptingSensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::TemptingPlayer]
    }

    fn sense(&mut self, mob: &mut C) {
        let targeting = Targeting::non_combat()
            .ignore_line_of_sight()
            .range(f64::from(mob.tempt_range() as f32));
        let origin = mob.body().position();
        let players: Vec<PlayerGlimpse> = mob
            .players()
            .iter()
            .filter(|player| !player.spectator)
            .copied()
            .collect();
        let mut tempting: Vec<PlayerGlimpse> = Vec::new();
        for player in players {
            if targeting.test(
                mob,
                &player.glimpse,
                player.seen_by_anyone,
                player.visibility,
            ) && player.hands.iter().any(|item| mob.tempting(*item))
                && !mob.has_passenger(player.glimpse.id)
            {
                tempting.push(player);
            }
        }
        tempting.sort_by(|left, right| {
            left.glimpse
                .distance_to_sqr(origin)
                .total_cmp(&right.glimpse.distance_to_sqr(origin))
        });
        mob.memories_mut().set_or_erase(
            TEMPTING_PLAYER,
            tempting.first().map(|player| EntityRef(player.glimpse.id)),
        );
    }
}

pub struct AdultSensor;

impl<C: BrainMob> Sensor<C> for AdultSensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::NearestVisibleAdult, MemoryKind::VisibleMobs]
    }

    fn sense(&mut self, mob: &mut C) {
        if !mob.memories().has(MemoryKind::VisibleMobs) {
            return;
        }
        let kind = mob.kind();
        let adult =
            visible_closest_of_kind(mob, kind, |_, living| living.kind == kind && !living.baby);
        mob.memories_mut().set_or_erase(
            NEAREST_VISIBLE_ADULT,
            adult.map(|living| EntityRef(living.id())),
        );
    }
}

pub struct AdultSensorAnyType;

impl<C: BrainMob> Sensor<C> for AdultSensorAnyType {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::NearestVisibleAdult, MemoryKind::VisibleMobs]
    }

    fn sense(&mut self, mob: &mut C) {
        if !mob.memories().has(MemoryKind::VisibleMobs) {
            return;
        }
        let adult = visible_closest(mob, |mob, living| {
            mob.followable_friendly(living.kind) && !living.baby
        });
        mob.memories_mut().set_or_erase(
            NEAREST_VISIBLE_ADULT,
            adult.map(|living| EntityRef(living.id())),
        );
    }
}

pub struct MobSensor<T, R> {
    pub scan_rate: i32,
    pub mob_test: T,
    pub ready_test: R,
    pub to_set: Memory<bool>,
    pub time_to_live: i64,
}

impl<C: BrainMob, T: Fn(&C, &Living) -> bool, R: ByMob<C, bool>> Sensor<C> for MobSensor<T, R> {
    fn scan_rate(&self) -> i32 {
        self.scan_rate
    }

    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::Mobs]
    }

    fn sense(&mut self, mob: &mut C) {
        if !self.ready_test.of(mob) {
            mob.memories_mut().erase(self.to_set.kind);
            return;
        }
        let Some(nearby) = mob
            .memories()
            .get(NEAREST_LIVING_ENTITIES)
            .map(|nearby| nearby.0.clone())
        else {
            return;
        };
        let present = nearby
            .into_iter()
            .filter_map(|id| mob.living(id))
            .any(|living| (self.mob_test)(mob, &living));
        if present {
            mob.memories_mut()
                .set_with_expiry(self.to_set, true, self.time_to_live);
        }
    }
}

const ITEM_SEARCH: [f64; 3] = [32.0, 16.0, 32.0];
const MAX_DISTANCE_TO_WANTED_ITEM: f64 = 32.0;

pub trait ItemSeer: BrainMob {
    fn items_near(&self, inflate: [f64; 3]) -> Vec<Glimpse>;

    fn wants_to_pick_up(&self, item: i32) -> bool;

    fn can_pick_up_loot(&self) -> bool;

    fn within_border(&self, block: [i32; 3]) -> bool;
}

pub struct NearestItemSensor;

impl<C: ItemSeer> Sensor<C> for NearestItemSensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::NearestVisibleWantedItem]
    }

    fn sense(&mut self, mob: &mut C) {
        let origin = mob.body().position();
        let mut items = mob.items_near(ITEM_SEARCH);
        items.sort_by(|left, right| {
            left.distance_to_sqr(origin)
                .total_cmp(&right.distance_to_sqr(origin))
        });
        let wanted = items.into_iter().find(|item| {
            mob.wants_to_pick_up(item.id)
                && item.distance_to_sqr(origin)
                    < MAX_DISTANCE_TO_WANTED_ITEM * MAX_DISTANCE_TO_WANTED_ITEM
                && MobView::line_of_sight(mob, item)
        });
        mob.memories_mut().set_or_erase(
            NEAREST_VISIBLE_WANTED_ITEM,
            wanted.map(|item| EntityRef(item.id)),
        );
    }
}
