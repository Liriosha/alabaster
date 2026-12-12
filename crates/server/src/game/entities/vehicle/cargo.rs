use calcite_items::ItemStack;
use calcite_nbt::{Compound, Tag};
use calcite_world::load_problems::slotted_items;

use crate::game::entities::load_codecs::identifier_of;
use crate::game::value_input::Input;
use crate::world::block_entities::{LootTable, save_items};

pub struct Cargo {
    pub items: Vec<Option<ItemStack>>,
    pub loot: Option<LootTable>,
}

impl Cargo {
    pub fn new(size: usize) -> Cargo {
        Cargo {
            items: vec![None; size],
            loot: None,
        }
    }

    pub fn load(&mut self, input: &mut Input) {
        self.items = vec![None; self.items.len()];
        let table = input.read("LootTable", identifier_of);
        let seed = input.long_or("LootTableSeed", 0);
        self.loot = table.map(|table| LootTable { table, seed });
        if self.loot.is_some() {
            return;
        }
        let mut problems = Vec::new();
        for (slot, stack) in slotted_items(input.tag, "Items", &mut problems) {
            if let Some(item) = self.items.get_mut(usize::from(slot)) {
                *item = Some(stack);
            }
        }
        for problem in problems {
            input.problems.report(problem);
        }
    }

    pub fn save(&self, put: &mut impl FnMut(&str, Tag)) {
        if let Some(loot) = &self.loot {
            put("LootTable", Tag::String(loot.table.clone()));
            if loot.seed != 0 {
                put("LootTableSeed", Tag::Long(loot.seed));
            }
            return;
        }
        let mut tag = Compound::new();
        save_items(&mut tag, &self.items, true);
        if let Some(items) = tag.remove("Items") {
            put("Items", items);
        }
    }

    pub fn take_items(&mut self) -> Vec<Option<ItemStack>> {
        let size = self.items.len();
        std::mem::replace(&mut self.items, vec![None; size])
    }
}
