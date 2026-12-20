use calcite_data::{Checks, draw_from};

use super::hurt::Place;
use crate::game::enchanted::damage_scene;
use crate::game::enchanted_conditions::{culprit_facts, damage_holds};
use crate::game::play::DamageSource;

pub fn equipment_drop_chance(source: &DamageSource, place: &Place, chance: f32) -> f32 {
    let Some(attacker) = source.causing.as_ref().filter(|attacker| attacker.living()) else {
        return chance;
    };
    let level = &place.world.levels[place.level];
    let mut own = attacker
        .drop_random
        .as_ref()
        .map(|random| random.lock().expect("a drop random is never poisoned"));
    let mut filter = Checks {
        loot: |json: &'static str, enchantment_level: i32| {
            damage_holds(
                level,
                json,
                (&culprit_facts(attacker), attacker.position),
                source,
                enchantment_level,
            )
        },
        draw: |draw| match own.as_deref_mut() {
            Some(random) => draw_from(random, draw),
            None => level.random.draw_shared(|random| draw_from(random, draw)),
        },
    };
    crate::game::enchanted::equipment_drop_chance(
        &attacker.worn_enchantments,
        &damage_scene(Some(attacker.kind), source),
        &mut filter,
        chance,
    )
}
