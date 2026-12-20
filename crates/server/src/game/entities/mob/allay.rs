use calcite_ai::MoveStyle;
use calcite_data::entity_data_ids::ALLAY_DATA_CAN_DUPLICATE;
use calcite_items::{EquipmentSlot, ItemStack};
use calcite_nbt::{Compound, Tag};
use calcite_pathfinding::NavigationKind;
use calcite_protocol::play::EntityValue;

use super::navigation::Navigation;
use super::voice::{Voice, sound_id};
use super::{MobKind, MobState};
use crate::game::entities::data::SynchedData;
use crate::game::entities::entity::Entity;
use crate::world::game_events::Vibrations;

pub const ALLAY: &str = "minecraft:allay";
pub const SOUND_VOLUME: f32 = 0.4;
pub const DUPLICATION_COOLDOWN: i64 = 6000;
pub const PICKUP_REACH: [f64; 3] = [1.0, 1.0, 1.0];
pub const VIBRATION_RADIUS: i32 = 16;
const FLYING_MAX_TURN: i32 = 20;
const REQUIRED_PATH_LENGTH: f32 = 48.0;
const INVENTORY: &str = "Inventory";
const LISTENER: &str = "listener";
const DUPLICATION_COOLDOWN_KEY: &str = "DuplicationCooldown";
const POTION_CONTENTS: &str = "minecraft:potion_contents";
const PREVENT_EQUIPMENT_DROP: &str = "minecraft:prevent_equipment_drop";

#[derive(Default)]
pub struct Allay {
    pub inventory: Option<ItemStack>,
    pub jukebox: Option<[i32; 3]>,
    pub duplication_cooldown: i64,
    pub vibrations: Vibrations,
}

pub fn constructed(mob: &mut MobState) {
    let follow_range = mob
        .living
        .attributes
        .value(calcite_data::attribute_ids::FOLLOW_RANGE);
    mob.navigation = Navigation::of(NavigationKind::Flying, &mob.living);
    mob.navigation.path.set_can_open_doors(false);
    mob.navigation.path.set_can_float(true);
    mob.navigation
        .path
        .set_required_path_length_for(REQUIRED_PATH_LENGTH, follow_range);
    mob.controls.movement.style = MoveStyle::Flying {
        max_turn: FLYING_MAX_TURN,
        hovers_in_place: true,
    };
}

pub fn is_allay(entity: &Entity) -> bool {
    allay_of(entity).is_some()
}

pub fn allay_of(entity: &Entity) -> Option<&Allay> {
    match &super::state(entity)?.kind {
        MobKind::Allay(allay) => Some(allay),
        _ => None,
    }
}

pub fn holding(mob: &MobState) -> Option<&ItemStack> {
    mob.equipment.get(EquipmentSlot::MainHand)
}

pub fn voice(holding: bool, voice: Voice) -> Option<u32> {
    let name = match voice {
        Voice::Ambient if holding => "minecraft:entity.allay.ambient_with_item",
        Voice::Ambient => "minecraft:entity.allay.ambient_without_item",
        Voice::Hurt => "minecraft:entity.allay.hurt",
        Voice::Death => "minecraft:entity.allay.death",
        Voice::Eat | Voice::Step => return None,
    };
    Some(sound_id(name))
}

pub fn can_add(inventory: Option<&ItemStack>, stack: &ItemStack) -> bool {
    inventory.is_none_or(|held| {
        held.same_item_same_components(stack) && held.count < held.max_stack_size()
    })
}

pub fn add(inventory: &mut Option<ItemStack>, stack: &ItemStack) -> i32 {
    match inventory {
        Some(held) if held.same_item_same_components(stack) => {
            let moved = stack.count.min(held.max_stack_size() - held.count);
            held.count += moved;
            stack.count - moved
        }
        Some(_) => stack.count,
        None => {
            *inventory = Some(stack.clone());
            0
        }
    }
}

fn considers_equal(first: &ItemStack, second: &ItemStack) -> bool {
    first.item == second.item
        && first.component(POTION_CONTENTS) == second.component(POTION_CONTENTS)
}

pub fn equipment_has_changed(previous: Option<&ItemStack>, current: Option<&ItemStack>) -> bool {
    match (previous, current) {
        (Some(previous), Some(current)) => !considers_equal(previous, current),
        (None, None) => false,
        _ => true,
    }
}

pub fn wants_to_pick_up(
    allay: &Allay,
    held: Option<&ItemStack>,
    griefing: bool,
    stack: &ItemStack,
) -> bool {
    held.is_some_and(|held| {
        griefing && can_add(allay.inventory.as_ref(), stack) && considers_equal(held, stack)
    })
}

pub fn pick_up(entity: &mut Entity, stack: &ItemStack, griefing: bool) -> Option<i32> {
    let mob = super::mob_mut(&mut entity.behavior);
    let held = mob.equipment.get(EquipmentSlot::MainHand).cloned();
    let MobKind::Allay(allay) = &mut mob.kind else {
        return None;
    };
    if !wants_to_pick_up(allay, held.as_ref(), griefing, stack)
        || !can_add(allay.inventory.as_ref(), stack)
    {
        return None;
    }
    let left = add(&mut allay.inventory, stack);
    Some(stack.count - left)
}

pub fn cooling_down(memories: Option<&calcite_ai::brain::Memories>) -> bool {
    memories.is_some_and(|memories| {
        memories.has(calcite_ai::brain::MemoryKind::ItemPickupCooldownTicks)
    })
}

pub fn can_pick_up_loot(mob: &MobState) -> bool {
    !cooling_down(mob.thinker.as_deref().map(|thinker| &thinker.mind.memories))
        && holding(mob).is_some()
}

pub fn drop_equipment(entity: &mut Entity, effects: &mut Vec<crate::game::entities::tick::Effect>) {
    let mob = super::mob_mut(&mut entity.behavior);
    let MobKind::Allay(allay) = &mut mob.kind else {
        return;
    };
    effects.extend(
        allay
            .inventory
            .take()
            .map(crate::game::entities::tick::Effect::Drop),
    );
    let Some(held) = mob.equipment.get(EquipmentSlot::MainHand).cloned() else {
        return;
    };
    if held.has_enchantment_effect(PREVENT_EQUIPMENT_DROP) {
        return;
    }
    effects.push(crate::game::entities::tick::Effect::Drop(held));
    super::wearing::set_item_slot(entity, EquipmentSlot::MainHand, None, effects);
}

pub fn spared(entity: &Entity, source: &crate::game::play::DamageSource) -> bool {
    let Some(causing) = source.causing.as_ref().filter(|causing| causing.player) else {
        return false;
    };
    liked_player(entity) == Some(causing.uuid)
}

pub fn liked_player(entity: &Entity) -> Option<u128> {
    if !is_allay(entity) {
        return None;
    }
    super::state(entity)
        .and_then(|mob| mob.thinker.as_deref())
        .and_then(|thinker| {
            thinker
                .mind
                .memories
                .get_copy(calcite_ai::brain::keys::LIKED_PLAYER)
        })
}

pub fn set_duplication_cooldown(allay: &mut Allay, data: &mut SynchedData, cooldown: i64) {
    allay.duplication_cooldown = cooldown;
    data.set(ALLAY_DATA_CAN_DUPLICATE, EntityValue::Bool(cooldown == 0));
}

pub fn duplicated(entity: &mut Entity) {
    let Entity { data, behavior, .. } = entity;
    let mob = super::mob_mut(behavior);
    mob.persistence_required = true;
    if let MobKind::Allay(allay) = &mut mob.kind {
        set_duplication_cooldown(allay, data, DUPLICATION_COOLDOWN);
    }
}

pub fn can_duplicate(data: &SynchedData) -> bool {
    data.boolean(ALLAY_DATA_CAN_DUPLICATE)
}

impl Allay {
    pub fn save(&self, put: &mut impl FnMut(&str, Tag)) {
        put(
            INVENTORY,
            Tag::List(self.inventory.iter().map(ItemStack::encode).collect()),
        );
        put(LISTENER, self.vibrations.save());
        put(
            DUPLICATION_COOLDOWN_KEY,
            Tag::Long(self.duplication_cooldown),
        );
    }

    pub fn load(&mut self, tag: &Compound, data: &mut SynchedData) {
        if let Some(saved) = tag.list(INVENTORY) {
            self.inventory = None;
            for stack in saved
                .iter()
                .filter_map(ItemStack::decode)
                .filter(|stack| !stack.is_empty())
            {
                add(&mut self.inventory, &stack);
            }
        }
        self.vibrations = Vibrations::load(tag.get(LISTENER));
        let cooldown = i64::from(tag.int(DUPLICATION_COOLDOWN_KEY).unwrap_or(0));
        set_duplication_cooldown(self, data, cooldown);
    }
}
