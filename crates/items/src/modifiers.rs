use calcite_data::enchantment_attributes;

use crate::stack::{EquipmentSlot, ItemStack};
use crate::value::Value;

const ATTRIBUTE_MODIFIERS: &str = "minecraft:attribute_modifiers";
const ENCHANTMENTS: &str = "minecraft:enchantments";
const MAX_DAMAGE: &str = "minecraft:max_damage";
const DAMAGE: &str = "minecraft:damage";
const UNBREAKABLE: &str = "minecraft:unbreakable";
const ADD_VALUE: u8 = 0;
const ADD_MULTIPLIED_BASE: u8 = 1;

pub struct Modifier {
    pub attribute: usize,
    pub id: String,
    pub amount: f64,
    pub operation: u8,
}

impl ItemStack {
    pub fn has_enchantment_effect(&self, kind: &str) -> bool {
        let Some(Value::Map(enchantments)) = self.component(ENCHANTMENTS) else {
            return false;
        };
        enchantments
            .iter()
            .any(|(enchantment, _)| match enchantment {
                Value::Reference(enchantment) => enchantment_attributes(*enchantment)
                    .effect_kinds
                    .contains(&kind),
                _ => unreachable!("enchantments map ids to levels"),
            })
    }

    pub fn is_broken(&self) -> bool {
        match (
            self.component(MAX_DAMAGE),
            self.component(UNBREAKABLE),
            self.component(DAMAGE),
        ) {
            (Some(Value::Int(max)), None, Some(Value::Int(damage))) => damage >= max,
            _ => false,
        }
    }

    pub fn attribute_with(&self, attribute: usize, base: f64, slot: EquipmentSlot) -> f64 {
        let mut value = base;
        for modifier in self.component_modifiers(slot) {
            if modifier.attribute == attribute {
                value += match modifier.operation {
                    ADD_VALUE => modifier.amount,
                    ADD_MULTIPLIED_BASE => modifier.amount * base,
                    _ => modifier.amount * value,
                };
            }
        }
        value
    }

    fn component_modifiers(&self, slot: EquipmentSlot) -> Vec<Modifier> {
        let mut found = Vec::new();
        if let Some(Value::List(entries)) = self.component(ATTRIBUTE_MODIFIERS) {
            for entry in entries {
                let Value::Record(fields) = entry else {
                    unreachable!("an attribute modifier is a record");
                };
                match fields.as_slice() {
                    [
                        Value::Reference(attribute),
                        Value::String(id),
                        Value::Double(amount),
                        Value::Enum(operation),
                        Value::Enum(group),
                        _,
                    ] => {
                        if group_matches(*group, slot) {
                            found.push(Modifier {
                                attribute: *attribute as usize,
                                id: id.clone(),
                                amount: *amount,
                                operation: *operation as u8,
                            });
                        }
                    }
                    _ => unreachable!("an attribute modifier has six fields"),
                }
            }
        }
        found
    }

    pub fn enchantments_in(&self, slot: EquipmentSlot) -> Vec<(u32, i32)> {
        self.enchantments()
            .into_iter()
            .filter(|(enchantment, _)| {
                enchantment_attributes(*enchantment)
                    .slots
                    .iter()
                    .any(|&group| group_matches(u16::from(group), slot))
            })
            .collect()
    }

    pub fn modifiers(&self, slot: EquipmentSlot) -> Vec<Modifier> {
        let mut found = self.component_modifiers(slot);
        if let Some(Value::Map(enchantments)) = self.component(ENCHANTMENTS) {
            for (enchantment, level) in enchantments {
                let (Value::Reference(enchantment), Value::Int(level)) = (enchantment, level)
                else {
                    unreachable!("enchantments map ids to levels");
                };
                let data = enchantment_attributes(*enchantment);
                if !data
                    .slots
                    .iter()
                    .any(|&group| group_matches(u16::from(group), slot))
                {
                    continue;
                }
                for effect in data.effects {
                    found.push(Modifier {
                        attribute: effect.attribute,
                        id: format!("{}/{}", effect.id, slot.name()),
                        amount: f64::from(effect.amount.calculate(*level)),
                        operation: effect.operation,
                    });
                }
            }
        }
        found
    }
}

fn group_matches(group: u16, slot: EquipmentSlot) -> bool {
    use EquipmentSlot::{Body, Chest, Feet, Head, Legs, MainHand, OffHand, Saddle};
    match group {
        0 => true,
        1 => slot == MainHand,
        2 => slot == OffHand,
        3 => matches!(slot, MainHand | OffHand),
        4 => slot == Feet,
        5 => slot == Legs,
        6 => slot == Chest,
        7 => slot == Head,
        8 => matches!(slot, Feet | Legs | Chest | Head | Body),
        9 => slot == Body,
        10 => slot == Saddle,
        _ => unreachable!("slot groups are 0 to 10"),
    }
}
