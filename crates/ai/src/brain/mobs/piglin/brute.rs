use calcite_random::RandomSource;

use crate::brain::Activity;
use crate::brain::keys::NEAREST_VISIBLE_ATTACKABLE_PLAYER;
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{Entities, EntityRef};
use crate::brain::sensor::Sensor;
use crate::brain::view::visible_all;

use super::super::hoglin::{Kin, kin_of};
use super::sensor::nearby_adult_piglins;
use super::{
    NEARBY_ADULT_PIGLINS, NEAREST_VISIBLE_NEMESIS, PiglinSound, PiglinView, anger, angry_target,
};

const ACTIVITIES: [Activity; 2] = [Activity::Fight, Activity::Idle];
const ACTIVITY_SOUND_CHANCE: f64 = 0.0125;

pub struct PiglinBruteSpecificSensor;

impl<C: PiglinView> Sensor<C> for PiglinBruteSpecificSensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![
            MemoryKind::VisibleMobs,
            MemoryKind::NearestVisibleNemesis,
            MemoryKind::NearbyAdultPiglins,
        ]
    }

    fn sense(&mut self, mob: &mut C) {
        let nemesis = visible_all(mob, |_, _| true)
            .into_iter()
            .find(|living| mob.kin(living.kind) == Kin::Nemesis)
            .map(|living| EntityRef(living.id()));
        let nearby = nearby_adult_piglins(mob);
        let memories = mob.memories_mut();
        memories.set_or_erase(NEAREST_VISIBLE_NEMESIS, nemesis);
        memories.set(NEARBY_ADULT_PIGLINS, Entities(nearby));
    }
}

pub fn find_nearest_valid_brute_target<C: PiglinView>(mob: &mut C) -> Option<i32> {
    if let Some(angry) = angry_target(mob)
        && anger::attackable_ignoring_line_of_sight(mob, angry)
    {
        return Some(angry);
    }
    if let Some(EntityRef(player)) = mob.memories().get_copy(NEAREST_VISIBLE_ATTACKABLE_PLAYER) {
        return Some(player);
    }
    mob.memories()
        .get_copy(NEAREST_VISIBLE_NEMESIS)
        .map(|EntityRef(nemesis)| nemesis)
}

pub fn is_nearest_valid_brute_target<C: PiglinView>(mob: &mut C, target: i32) -> bool {
    find_nearest_valid_brute_target(mob) == Some(target)
}

pub fn brute_was_hurt_by<C: PiglinView>(mob: &mut C, attacker: i32) {
    if !matches!(kin_of(mob, attacker), Kin::Piglin | Kin::PiglinBrute) {
        anger::maybe_retaliate(mob, attacker);
    }
}

fn play_activity_sound<C: PiglinView>(mob: &mut C) {
    if mob.mind().active_non_core_activity() == Some(Activity::Fight) {
        mob.piglin_sound(PiglinSound::Angry);
    }
}

pub fn brute_update_activity<C: PiglinView>(mob: &mut C) {
    let old = mob.mind().active_non_core_activity();
    mob.mind_mut()
        .set_active_activity_to_first_valid(&ACTIVITIES);
    if old != mob.mind().active_non_core_activity() {
        play_activity_sound(mob);
    }
    let aggressive = mob.memories().has(MemoryKind::AttackTarget);
    mob.set_aggressive(aggressive);
}

pub fn maybe_play_activity_sound<C: PiglinView>(mob: &mut C) {
    if f64::from(mob.level_random().next_float()) < ACTIVITY_SOUND_CHANCE {
        play_activity_sound(mob);
    }
}
