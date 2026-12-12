use calcite_items::{EquipmentSlot, ItemStack};
use calcite_random::RandomSource;
use calcite_world::special_multiplier;

use super::{MobState, provided};
use crate::game::entities::default_stack;
use crate::game::special_dates::is_halloween;

const HARD: u8 = 3;
const WEARING_CHANCE: f32 = 0.15;
const ARMOR_UPGRADES: i32 = 3;
const ARMOR_UPGRADE_CHANCE: f32 = 0.1087;
const ARMOR_TYPES: i32 = 3;
const HARD_PARTIAL_CHANCE: f32 = 0.1;
const PARTIAL_CHANCE: f32 = 0.25;
const WEAPON_ENCHANT_CHANCE: f32 = 0.25;
const ARMOR_ENCHANT_CHANCE: f32 = 0.5;
const SPAWN_PROVIDER: &str = "minecraft:mob_spawn_equipment";
const POPULATION_ORDER: [EquipmentSlot; 4] = [
    EquipmentSlot::Head,
    EquipmentSlot::Chest,
    EquipmentSlot::Legs,
    EquipmentSlot::Feet,
];
const ARMOR_SLOTS: [EquipmentSlot; 4] = [
    EquipmentSlot::Feet,
    EquipmentSlot::Legs,
    EquipmentSlot::Chest,
    EquipmentSlot::Head,
];
const MATERIALS: [&str; 6] = [
    "leather",
    "copper",
    "golden",
    "chainmail",
    "iron",
    "diamond",
];
const HALLOWEEN_HEAD_CHANCE: f32 = 0.25;
const JACK_O_LANTERN_CHANCE: f32 = 0.1;
const JACK_O_LANTERN: &str = "minecraft:jack_o_lantern";
const CARVED_PUMPKIN: &str = "minecraft:carved_pumpkin";

#[derive(Clone, Copy)]
pub struct Hazard {
    pub difficulty: u8,
    pub effective: f32,
}

impl Hazard {
    pub fn special(&self) -> f32 {
        special_multiplier(self.effective)
    }

    pub fn hard(&self) -> bool {
        self.difficulty == HARD
    }
}

fn armor_piece(slot: EquipmentSlot, armor_type: i32) -> Option<String> {
    let piece = match slot {
        EquipmentSlot::Head => "helmet",
        EquipmentSlot::Chest => "chestplate",
        EquipmentSlot::Legs => "leggings",
        EquipmentSlot::Feet => "boots",
        _ => return None,
    };
    let material = MATERIALS.get(usize::try_from(armor_type).ok()?)?;
    Some(format!("minecraft:{material}_{piece}"))
}

pub fn populate_default_armor(mob: &mut MobState, random: &mut impl RandomSource, hazard: &Hazard) {
    if random.next_float() >= WEARING_CHANCE * hazard.special() {
        return;
    }
    let mut armor_type = random.next_int_bounded(ARMOR_TYPES);
    for _ in 0..ARMOR_UPGRADES {
        if random.next_float() < ARMOR_UPGRADE_CHANCE {
            armor_type += 1;
        }
    }
    let partial_chance = if hazard.hard() {
        HARD_PARTIAL_CHANCE
    } else {
        PARTIAL_CHANCE
    };
    for (index, slot) in POPULATION_ORDER.into_iter().enumerate() {
        if index > 0 && random.next_float() < partial_chance {
            break;
        }
        if mob.equipment.get(slot).is_some() {
            continue;
        }
        if let Some(stack) = armor_piece(slot, armor_type).and_then(|name| default_stack(&name)) {
            mob.equipment.set(slot, Some(stack));
        }
    }
}

pub fn wear_halloween_head(mob: &mut MobState, random: &mut impl RandomSource) {
    if mob.equipment.get(EquipmentSlot::Head).is_none()
        && is_halloween()
        && random.next_float() < HALLOWEEN_HEAD_CHANCE
    {
        let head = if random.next_float() < JACK_O_LANTERN_CHANCE {
            JACK_O_LANTERN
        } else {
            CARVED_PUMPKIN
        };
        mob.equipment.set(EquipmentSlot::Head, default_stack(head));
        mob.equipment.set_drop_chance(EquipmentSlot::Head, 0.0);
    }
}

pub fn enchant_spawned_equipment(
    mob: &mut MobState,
    random: &mut impl RandomSource,
    hazard: &Hazard,
) {
    enchant_spawned_weapon(mob, random, hazard);
    enchant_spawned_armor(mob, random, hazard);
}

pub fn enchant_spawned_weapon(mob: &mut MobState, random: &mut impl RandomSource, hazard: &Hazard) {
    enchant_slot(
        mob,
        EquipmentSlot::MainHand,
        random,
        WEAPON_ENCHANT_CHANCE,
        hazard,
    );
}

pub fn enchant_spawned_armor(mob: &mut MobState, random: &mut impl RandomSource, hazard: &Hazard) {
    for slot in ARMOR_SLOTS {
        enchant_slot(mob, slot, random, ARMOR_ENCHANT_CHANCE, hazard);
    }
}

fn enchant_slot(
    mob: &mut MobState,
    slot: EquipmentSlot,
    random: &mut impl RandomSource,
    chance: f32,
    hazard: &Hazard,
) {
    let Some(mut stack) = mob.equipment.get(slot).cloned() else {
        return;
    };
    if random.next_float() >= chance * hazard.special() {
        return;
    }
    enchant_from_provider(&mut stack, random, hazard);
    mob.equipment.set(slot, Some(stack));
}

pub fn enchant_from_provider(
    stack: &mut ItemStack,
    random: &mut impl RandomSource,
    hazard: &Hazard,
) {
    provided::enchant_from_provider(stack, SPAWN_PROVIDER, random, hazard.special());
}
