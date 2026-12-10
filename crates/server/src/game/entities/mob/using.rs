use calcite_data::entity_data_ids::LIVING_ENTITY_DATA_LIVING_ENTITY_FLAGS;
use calcite_items::{EquipmentSlot, ItemStack};
use calcite_protocol::play::{self, EntityValue};

use crate::game::entities::data::SynchedData;
use crate::game::play::equipment::slot_packet;
use crate::game::play::item_use::{KineticEnemies, use_duration};

pub const FLAGS_SLOT: u8 = LIVING_ENTITY_DATA_LIVING_ENTITY_FLAGS;
const USING_FLAG: u8 = 1;
const OFF_HAND_FLAG: u8 = 2;

pub struct ItemUse {
    pub item: ItemStack,
    pub remaining: i32,
    pub enemies: Option<KineticEnemies>,
}

fn with_flag(flags: u8, flag: u8, on: bool) -> u8 {
    if on { flags | flag } else { flags & !flag }
}

pub fn flags(data: &SynchedData) -> u8 {
    data.byte(FLAGS_SLOT)
}

pub fn set_flags(data: &mut SynchedData, flags: u8) {
    data.set(FLAGS_SLOT, EntityValue::Byte(flags));
}

pub fn is_using(flags: u8) -> bool {
    flags & USING_FLAG != 0
}

pub fn used_hand(flags: u8) -> EquipmentSlot {
    if flags & OFF_HAND_FLAG != 0 {
        EquipmentSlot::OffHand
    } else {
        EquipmentSlot::MainHand
    }
}

pub struct Started {
    pub packet: Vec<u8>,
    pub vibrates: bool,
}

pub fn start_using(
    using: &mut Option<ItemUse>,
    flags: &mut u8,
    (id, stack): (i32, Option<&ItemStack>),
    hand: EquipmentSlot,
) -> Option<Started> {
    let stack = stack.filter(|stack| !stack.is_empty())?;
    if is_using(*flags) {
        return None;
    }
    let enemies = stack.is_kinetic_weapon().then(KineticEnemies::default);
    *using = Some(ItemUse {
        item: stack.clone(),
        remaining: use_duration(stack),
        enemies,
    });
    let packet = play::set_equipment(id, &[slot_packet(hand, Some(stack))]);
    *flags = with_flag(
        with_flag(*flags, USING_FLAG, true),
        OFF_HAND_FLAG,
        hand == EquipmentSlot::OffHand,
    );
    Some(Started {
        packet,
        vibrates: stack.interact_vibrations(),
    })
}

pub fn stop_using(using: &mut Option<ItemUse>, flags: &mut u8) -> bool {
    let was_using = is_using(*flags);
    *flags = with_flag(*flags, USING_FLAG, false);
    let used = using.take();
    was_using && used.is_some_and(|use_of| use_of.item.interact_vibrations())
}

pub fn ticks_using(using: &Option<ItemUse>, flags: u8) -> i32 {
    match using {
        Some(use_of) if is_using(flags) => use_duration(&use_of.item) - use_of.remaining,
        _ => 0,
    }
}
