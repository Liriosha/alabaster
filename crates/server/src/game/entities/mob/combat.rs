use calcite_nbt::{Compound, Tag};

use crate::game::play::{CombatTracker, Culprit};

const LAST_HURT_BY_PLAYER: &str = "last_hurt_by_player";
const LAST_HURT_BY_PLAYER_TIME: &str = "last_hurt_by_player_memory_time";
const LAST_HURT_BY_MOB: &str = "last_hurt_by_mob";
const TICKS_SINCE_HURT_BY_MOB: &str = "ticks_since_last_hurt_by_mob";
const HURT_BY_MOB_TIMEOUT: i32 = 100;
const DAMAGE_SOURCE_TIMEOUT: i64 = 40;

#[derive(Clone, Copy)]
pub struct HurtBy {
    pub uuid: u128,
    pub id: Option<i32>,
    pub time: i32,
}

#[derive(Default)]
#[repr(C)]
pub struct MobCombat {
    pub damage_cooldown: i32,
    pub last_hurt: f32,
    pub dead: bool,
    pub player_memory: i32,
    pub hurt_by_mob_stamp: i32,
    pub last_attacker: Option<i32>,
    pub hurt_mob: Option<(i32, i32)>,
    pub hurt_by_mob: Option<HurtBy>,
    pub hurt_by_player: Option<HurtBy>,
    pub last_damage: Option<(usize, i64)>,
    pub tracker: CombatTracker,
    pub last_blow_worn: Option<Vec<(u32, i32)>>,
    pub last_blow: Option<(crate::world::game_events::Blow, i64)>,
    pub mob_credit: Option<Culprit>,
    pub player_credit: Option<Culprit>,
}

pub fn uuid_of(tag: Option<&Tag>) -> Option<u128> {
    match tag {
        Some(Tag::IntArray(parts)) => match parts[..] {
            [a, b, c, d] => Some(
                [a, b, c, d]
                    .iter()
                    .fold(0u128, |uuid, part| (uuid << 32) | u128::from(*part as u32)),
            ),
            _ => None,
        },
        _ => None,
    }
}

impl MobCombat {
    pub fn load(&mut self, tag: &Compound, tick_count: i32) {
        self.hurt_by_player = uuid_of(tag.get(LAST_HURT_BY_PLAYER)).map(|uuid| HurtBy {
            uuid,
            id: None,
            time: tick_count,
        });
        self.player_memory = tag.int(LAST_HURT_BY_PLAYER_TIME).unwrap_or(0);
        self.hurt_by_mob_stamp =
            tick_count.wrapping_sub(tag.int(TICKS_SINCE_HURT_BY_MOB).unwrap_or(0));
        self.hurt_by_mob = uuid_of(tag.get(LAST_HURT_BY_MOB)).map(|uuid| HurtBy {
            uuid,
            id: None,
            time: self.hurt_by_mob_stamp,
        });
    }

    pub fn save(&self, tick_count: i32, put: &mut impl FnMut(&str, Tag)) {
        if let Some(player) = self.hurt_by_player {
            put(LAST_HURT_BY_PLAYER, Tag::from_uuid(player.uuid));
            put(LAST_HURT_BY_PLAYER_TIME, Tag::Int(self.player_memory));
        }
        if let Some(mob) = self.hurt_by_mob {
            put(LAST_HURT_BY_MOB, Tag::from_uuid(mob.uuid));
            put(
                TICKS_SINCE_HURT_BY_MOB,
                Tag::Int(tick_count.wrapping_sub(mob.time)),
            );
        }
    }

    pub fn remember(&mut self, culprit: &Culprit, tick_count: i32, memory: i32, anger: bool) {
        if anger && culprit.living() {
            self.hurt_by_mob = Some(HurtBy {
                uuid: culprit.uuid,
                id: Some(culprit.entity_id),
                time: tick_count,
            });
            self.hurt_by_mob_stamp = tick_count;
            self.mob_credit = Some(culprit.clone());
        }
        if let Some((blamed, credit)) = culprit.blamed_player() {
            self.hurt_by_player = blamed.map(|uuid| HurtBy {
                uuid,
                id: credit.map(|credit| credit.entity_id),
                time: tick_count,
            });
            self.player_memory = if blamed.is_some() { memory } else { 0 };
            self.player_credit = credit.cloned();
        }
    }

    pub fn tick_memories(&mut self, tick_count: i32, alive: impl Fn(&HurtBy) -> Option<bool>) {
        if self.player_memory > 0 {
            self.player_memory -= 1;
        } else {
            self.hurt_by_player = None;
        }
        if let Some(mob) = self.hurt_by_mob
            && let Some(alive) = alive(&mob)
            && (!alive || tick_count.wrapping_sub(mob.time) > HURT_BY_MOB_TIMEOUT)
        {
            self.forget_hurt_by_mob(tick_count);
        }
    }

    pub fn forget_hurt_by_mob(&mut self, tick_count: i32) {
        self.hurt_by_mob = None;
        self.hurt_by_mob_stamp = tick_count;
    }

    pub fn killed_by_player(&self) -> bool {
        self.player_memory > 0
    }

    pub fn kill_credit(&self) -> Option<&Culprit> {
        if let Some(player) = self.hurt_by_player {
            return self
                .player_credit
                .as_ref()
                .filter(|credit| credit.uuid == player.uuid);
        }
        let uuid = self.hurt_by_mob?.uuid;
        self.mob_credit
            .as_ref()
            .filter(|credit| credit.uuid == uuid)
    }

    pub fn remembers(&self, uuid: u128) -> bool {
        [self.hurt_by_player, self.hurt_by_mob]
            .iter()
            .flatten()
            .any(|memory| memory.uuid == uuid)
    }

    pub fn rebind(&mut self, uuid: u128, found: Option<&Culprit>) {
        if self
            .hurt_by_player
            .is_some_and(|memory| memory.uuid == uuid)
        {
            self.player_credit = found.cloned();
        }
        if self.hurt_by_mob.is_some_and(|memory| memory.uuid == uuid) {
            self.mob_credit = found.cloned();
        }
    }

    pub fn unresolved_memories(&self) -> [Option<u128>; 2] {
        let unresolved = |memory: Option<HurtBy>, credit: &Option<Culprit>| {
            memory
                .map(|memory| memory.uuid)
                .filter(|uuid| credit.as_ref().is_none_or(|credit| credit.uuid != *uuid))
        };
        [
            unresolved(self.hurt_by_player, &self.player_credit),
            unresolved(self.hurt_by_mob, &self.mob_credit),
        ]
    }

    pub fn resolve_memories(&mut self, [player, mob]: [Option<Culprit>; 2]) {
        if let Some(player) = player.filter(|culprit| culprit.player) {
            self.player_credit = Some(player);
        }
        if let Some(mob) = mob.filter(Culprit::living) {
            self.mob_credit = Some(mob);
        }
    }

    pub fn recent_damage(&self, game_time: i64) -> Option<usize> {
        self.recent_hurt(game_time).map(|(kind, _)| kind)
    }

    pub fn recent_hurt(&self, game_time: i64) -> Option<(usize, Option<i32>)> {
        self.last_damage
            .filter(|(_, stamp)| game_time - stamp <= DAMAGE_SOURCE_TIMEOUT)
            .map(|(kind, _)| (kind, self.last_attacker))
    }
}
