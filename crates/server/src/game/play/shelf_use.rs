use crate::outbox::Outbox;
use calcite_data::BlockState;
use calcite_items::{EquipmentSlot, ItemStack};
use calcite_protocol::play::BlockHit;

use super::PlayListener;
use crate::game::Shared;
use crate::world::blocks::{Pos, sound_event};
use crate::world::interaction::{BlockUse, Outcome, facing, is_true, selectable_slot};

const ROWS: i32 = 1;
const COLUMNS: i32 = 3;
const SLOTS: usize = 3;
const HOTBAR: usize = 9;
const POWERED: &str = "powered";
const USE_EFFECTS: &str = "minecraft:use_effects";
const ITEM_INTERACT_FINISH: &str = "minecraft:item_interact_finish";
const ENTITY_INTERACT: &str = "minecraft:entity_interact";
const TAKE: &str = "minecraft:block.shelf.take_item";
const SWAP: &str = "minecraft:block.shelf.single_swap";
const PUT: &str = "minecraft:block.shelf.place_item";
const MULTI_SWAP: &str = "minecraft:block.shelf.multi_swap";

fn present(stack: Option<ItemStack>) -> Option<ItemStack> {
    stack.filter(|stack| !stack.is_empty())
}

fn quiet(stack: Option<&ItemStack>) -> bool {
    stack.is_some_and(|stack| {
        !stack.is_empty() && stack.component(USE_EFFECTS).is_some() && !stack.interact_vibrations()
    })
}

impl PlayListener {
    pub(super) fn use_on_shelf(
        &mut self,
        state: BlockState,
        hit: BlockHit,
        slot: EquipmentSlot,
        commands: &Outbox,
        shared: &mut Shared,
    ) -> BlockUse {
        let pos = hit.pos;
        let level = &shared.world.levels[self.level];
        if slot != EquipmentSlot::MainHand || !level.is_shelf(pos) {
            return BlockUse::Pass;
        }
        let Some(target) = facing(state).and_then(|facing| {
            selectable_slot(facing, pos, hit.direction, hit.location(), ROWS, COLUMNS)
        }) else {
            return BlockUse::Pass;
        };
        let used = if is_true(state, POWERED) {
            self.swap_hotbar(pos, shared)
        } else {
            self.swap_single(pos, target, shared)
        };
        let mut effects = Vec::new();
        shared.world.levels[self.level].drain_events(&mut effects);
        self.apply_effects(commands, effects);
        used
    }

    fn swap_single(&mut self, pos: Pos, target: usize, shared: &mut Shared) -> BlockUse {
        let held = present(
            self.inventory
                .item_by_slot(EquipmentSlot::MainHand)
                .cloned(),
        );
        let level = &mut shared.world.levels[self.level];
        let removed = level.swap_shelf_item(pos, target, held.clone());
        let kept = if self.has_infinite_materials() && removed.is_none() {
            held.clone()
        } else {
            removed.clone()
        };
        let event = (!quiet(kept.as_ref())).then_some(ITEM_INTERACT_FINISH);
        self.inventory
            .set_item_by_slot(EquipmentSlot::MainHand, kept);
        level.shelf_changed(pos, event);
        let sound = match (&removed, &held) {
            (Some(_), None) => TAKE,
            (Some(_), Some(_)) => SWAP,
            (None, None) => return BlockUse::Pass,
            (None, Some(_)) => PUT,
        };
        level.play_sound(sound_event(sound), pos, 1.0, 1.0);
        BlockUse::Used(Outcome {
            server_swing: true,
            ..Outcome::default()
        })
    }

    fn swap_hotbar(&mut self, pos: Pos, shared: &mut Shared) -> BlockUse {
        let level = &mut shared.world.levels[self.level];
        let chain = level.shelf_chain(pos);
        if chain.is_empty() {
            return BlockUse::Consumed;
        }
        let mut swapped = false;
        for (index, part) in chain.iter().enumerate() {
            if !level.is_shelf(*part) {
                continue;
            }
            for slot in 0..SLOTS {
                let Some(inventory_slot) =
                    (HOTBAR + index * SLOTS + slot).checked_sub(chain.len() * SLOTS)
                else {
                    continue;
                };
                let placed = present(self.inventory.get(inventory_slot).cloned());
                self.inventory.set(inventory_slot, None);
                let removed = level.swap_shelf_item(*part, slot, placed.clone());
                if placed.is_some() || removed.is_some() {
                    self.inventory.set(inventory_slot, removed);
                    swapped = true;
                }
            }
            level.shelf_changed(*part, Some(ENTITY_INTERACT));
        }
        if !swapped {
            return BlockUse::Consumed;
        }
        level.play_sound(sound_event(MULTI_SWAP), pos, 1.0, 1.0);
        BlockUse::Used(Outcome {
            server_swing: true,
            ..Outcome::default()
        })
    }
}
