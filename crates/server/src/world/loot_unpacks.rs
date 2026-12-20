use std::cell::RefCell;

use calcite_items::ItemStack;
use calcite_loot::{
    LootParams, LootRandom, LootTable, PackedHolder, PackedLoot, SlotItems, fill,
    loot_table_or_empty,
};
use calcite_random::LegacyRandom;

use super::Level;
use crate::log;

const OVERFILLED: &str = "Tried to over-fill a container";

#[derive(Default)]
pub struct LootUnpacks {
    done: RefCell<Vec<Unpacked>>,
    cargo: Vec<(i32, Vec<Option<ItemStack>>)>,
}

struct Unpacked {
    holder: PackedHolder,
    items: SlotItems,
    changed: bool,
}

pub fn fill_items<R: LootRandom>(
    table: &LootTable,
    params: &LootParams<'_>,
    random: &mut R,
    items: &mut [Option<ItemStack>],
) -> bool {
    let empty_slots = (0..items.len())
        .filter(|&slot| items[slot].as_ref().is_none_or(ItemStack::is_empty))
        .collect();
    let filled = crate::uncaught::uncaught(fill(table, params, random, empty_slots));
    if filled.overfilled {
        log::warn(OVERFILLED);
    }
    let changed = !filled.stacks.is_empty();
    for (slot, stack) in filled.stacks {
        items[slot] = (!stack.is_empty()).then_some(stack);
    }
    changed
}

impl Level {
    pub(in crate::world) fn unpacked_cargo(&self, slots: &SlotItems) -> SlotItems {
        match slots.packed() {
            Some(packed) => self.unpack_in_roll(packed, slots, None),
            None => slots.clone(),
        }
    }

    pub fn unpacked_container_items(&self, pos: super::blocks::Pos) -> Vec<Option<ItemStack>> {
        self.block_entity(pos)
            .map(|entity| self.unpacked_cargo(&entity.slot_items()).container_items())
            .unwrap_or_default()
    }

    pub(in crate::world) fn unpack_in_roll(
        &self,
        packed: &PackedLoot,
        items: &SlotItems,
        mut outer: Option<&mut dyn LootRandom>,
    ) -> SlotItems {
        if let Some(done) = self
            .loot_unpacks
            .done
            .borrow()
            .iter()
            .find(|done| done.holder == packed.holder)
        {
            return done.items.clone();
        }
        let table = loot_table_or_empty(&packed.table);
        let mut filled = items.container_items();
        let params = LootParams {
            state: None,
            origin: packed.origin,
            tool: None,
            breaker: false,
            block_entity: None,
            explosion_radius: None,
            entity: None,
            level: self,
            dynamic: &[],
            container: None,
            additional_cost: false,
            enchantment: None,
        };
        let mut fill_with = |random: &mut dyn LootRandom| {
            fill_items(&table, &params, &mut &mut *random, &mut filled)
        };
        let changed = if packed.seed != 0 {
            Some(fill_with(&mut LegacyRandom::new(packed.seed)))
        } else if let Some(key) = &table.random_sequence {
            self.fill_on_sequence(key, outer, &mut fill_with)
        } else {
            let mut changed = None;
            if !outer.as_mut().is_some_and(|outer| {
                outer.with_level(&mut |random| changed = Some(fill_with(random)))
            }) {
                changed = Some(self.random.draw_shared(|random| fill_with(random)));
            }
            changed
        };
        let Some(changed) = changed else {
            return items.clone();
        };
        let unpacked = SlotItems::of_container(&filled);
        self.loot_unpacks.done.borrow_mut().push(Unpacked {
            holder: packed.holder,
            items: unpacked.clone(),
            changed,
        });
        unpacked
    }

    fn fill_on_sequence(
        &self,
        key: &str,
        outer: Option<&mut dyn LootRandom>,
        fill_with: &mut dyn FnMut(&mut dyn LootRandom) -> bool,
    ) -> Option<bool> {
        let mut changed = None;
        if outer.is_some_and(|outer| {
            outer.with_sequence(key, &mut |random| changed = Some(fill_with(random)))
        }) {
            return changed;
        }
        let mut sequences = self.sequences.try_lock()?;
        Some(fill_with(&mut sequences.get(key, self.world_seed)))
    }

    pub fn settle_unpacks(&mut self) {
        for unpacked in std::mem::take(self.loot_unpacks.done.get_mut()) {
            match unpacked.holder {
                PackedHolder::Block(pos) => {
                    if let Some(container) = self
                        .block_entity_mut(pos)
                        .and_then(|entity| entity.container_mut())
                    {
                        container.loot = None;
                        container.items = unpacked.items.container_items();
                    }
                    if unpacked.changed {
                        self.block_entity_changed(pos);
                    }
                }
                PackedHolder::Entity(id) => self
                    .loot_unpacks
                    .cargo
                    .push((id, unpacked.items.container_items())),
            }
        }
    }

    pub fn take_cargo_unpacks(&mut self) -> Vec<(i32, Vec<Option<ItemStack>>)> {
        self.settle_unpacks();
        std::mem::take(&mut self.loot_unpacks.cargo)
    }
}
