use calcite_data::{
    ValueFilter, ValueRequirement, ValueScene, enchantment_attributes, modify_value, reads_loot,
};
use calcite_items::{EquipmentSlot, ItemStack};
use calcite_random::LegacyRandom;

use super::enchanted_conditions::StruckVictim;
use super::play::DamageSource;

pub const DAMAGE: &str = "minecraft:damage";
pub const KNOCKBACK: &str = "minecraft:knockback";
pub const DAMAGE_PROTECTION: &str = "minecraft:damage_protection";
pub const EQUIPMENT_DROPS: &str = "minecraft:equipment_drops";
pub const MOB_EXPERIENCE: &str = "minecraft:mob_experience";
const WORN_KINDS: [&str; 2] = [EQUIPMENT_DROPS, MOB_EXPERIENCE];

pub fn damage_scene(victim: Option<usize>, source: &DamageSource) -> ValueScene {
    ValueScene {
        tool: None,
        this: victim,
        attacker: source.causing.as_ref().map(|causing| causing.kind),
        direct_attacker: source.direct.as_ref().map(|direct| direct.kind),
        damage_type: Some(source.kind),
    }
}

pub fn item_scene(tool: u32) -> ValueScene {
    ValueScene {
        tool: Some(tool),
        ..ValueScene::default()
    }
}

pub fn entity_scene(this: usize) -> ValueScene {
    ValueScene {
        this: Some(this),
        ..ValueScene::default()
    }
}

pub fn worn<'a>(
    equipment: impl IntoIterator<Item = (EquipmentSlot, &'a ItemStack)>,
) -> Vec<(u32, i32)> {
    equipment
        .into_iter()
        .flat_map(|(slot, stack)| stack.enchantments_in(slot))
        .collect()
}

pub fn immunity_reads_loot(worn: &[(u32, i32)]) -> bool {
    worn.iter().any(|&(enchantment, _)| {
        enchantment_attributes(enchantment)
            .damage_immunity
            .iter()
            .any(|requirement| matches!(requirement, ValueRequirement::Loot(_)))
    })
}

pub fn immune_through(
    worn: &[(u32, i32)],
    scene: &ValueScene,
    filter: &mut dyn ValueFilter,
) -> bool {
    let mut immune = false;
    for &(enchantment, level) in worn {
        immune = immune
            || enchantment_attributes(enchantment)
                .damage_immunity
                .iter()
                .any(|requirement| requirement.holds(scene, level, filter));
    }
    immune
}

pub fn weapon_value(
    weapon: &ItemStack,
    kind: &str,
    scene: &ValueScene,
    filter: &mut dyn ValueFilter,
    value: f32,
) -> f32 {
    modify_value(&weapon.enchantments(), kind, scene, filter, value)
}

pub fn weapon_reads_loot(weapon: &ItemStack, kinds: &[&str]) -> bool {
    let enchantments = weapon.enchantments();
    kinds.iter().any(|kind| reads_loot(&enchantments, kind))
}

pub fn worn_value_enchantments<'a>(
    worn: impl Fn(EquipmentSlot) -> Option<&'a ItemStack>,
) -> Vec<(u32, i32)> {
    let reads_worn = |enchantment: u32| {
        enchantment_attributes(enchantment)
            .values
            .iter()
            .any(|effect| WORN_KINDS.contains(&effect.kind))
    };
    let mut found = Vec::new();
    for slot in EquipmentSlot::VALUES {
        if let Some(stack) = worn(slot).filter(|stack| !stack.is_empty()) {
            found.extend(
                stack
                    .enchantments_in(slot)
                    .into_iter()
                    .filter(|&(enchantment, _)| reads_worn(enchantment)),
            );
        }
    }
    found
}

pub fn wears_equipment_drops(worn: &[(u32, i32)]) -> bool {
    worn.iter().any(|&(enchantment, _)| {
        enchantment_attributes(enchantment)
            .values
            .iter()
            .any(|effect| effect.kind == EQUIPMENT_DROPS)
    })
}

pub fn equipment_drop_chance(
    worn: &[(u32, i32)],
    scene: &ValueScene,
    filter: &mut dyn ValueFilter,
    chance: f32,
) -> f32 {
    [true, false].into_iter().fold(chance, |chance, on_victim| {
        worn.iter().fold(chance, |chance, &(enchantment, level)| {
            enchantment_attributes(enchantment)
                .values
                .iter()
                .filter(|effect| effect.kind == EQUIPMENT_DROPS && effect.on_victim == on_victim)
                .fold(chance, |chance, effect| {
                    effect.apply((scene, level), filter, chance)
                })
        })
    })
}

pub fn mob_experience(
    worn: &[(u32, i32)],
    killed: usize,
    filter: &mut dyn ValueFilter,
    amount: i32,
) -> i32 {
    modify_value(
        worn,
        MOB_EXPERIENCE,
        &entity_scene(killed),
        filter,
        amount as f32,
    ) as i32
}

#[derive(Clone, Copy)]
pub struct WeaponKnockback<'a> {
    pub weapon: Option<&'a ItemStack>,
    pub base: f32,
    pub bonus: f32,
}

impl WeaponKnockback<'_> {
    pub fn reads_loot(&self) -> bool {
        self.weapon
            .is_some_and(|weapon| weapon_reads_loot(weapon, &[KNOCKBACK]))
    }

    pub fn power(&self, struck: &StruckVictim, random: &mut LegacyRandom) -> f32 {
        let modified = match self.weapon {
            Some(weapon) => struck.weapon_value(random, (weapon, KNOCKBACK), self.base),
            None => self.base,
        };
        modified / 2.0 + self.bonus
    }
}
