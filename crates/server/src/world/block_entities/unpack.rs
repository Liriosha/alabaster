use calcite_items::ItemStack;
use calcite_loot::loot_table_or_empty;
use calcite_loot::{EntityParams, Escaped, LootParams, roll};
use calcite_random::LegacyRandom;

use super::{BlockEntity, LootTable, Pos};
use crate::world::Level;
use crate::world::drops::center;
use crate::world::explorer_maps::Exploring;
use crate::world::loot_unpacks::fill_items;

impl Level {
    pub fn chest_loot(
        &mut self,
        table: &calcite_loot::LootTable,
        origin: [f64; 3],
        opener: Option<&EntityParams>,
    ) -> Result<Vec<ItemStack>, Escaped> {
        let mut random = self.random.clone();
        let sequences = self.sequences.clone();
        let world_seed = self.world_seed;
        let exploring = Exploring::new(self);
        let params = LootParams {
            state: None,
            origin,
            tool: None,
            breaker: false,
            block_entity: None,
            explosion_radius: None,
            entity: opener,
            level: &exploring,
            dynamic: &[],
            container: None,
            additional_cost: false,
            enchantment: None,
        };
        let drops = match &table.random_sequence {
            Some(sequence) => roll(
                table,
                &params,
                &mut sequences.lock().get(sequence, world_seed),
            ),
            None => roll(table, &params, &mut random),
        };
        if table.random_sequence.is_none() {
            self.random = random;
        }
        self.settle_unpacks();
        drops
    }

    pub fn unpack_loot(&mut self, pos: Pos, opener: Option<&EntityParams>) -> Option<String> {
        if self
            .block_entity(pos)
            .and_then(BlockEntity::container)
            .is_some_and(|container| container.loot.is_none())
        {
            return None;
        }
        let loot = self.block_entity_mut(pos)?.container_mut()?.loot.take()?;
        let mut items = std::mem::take(&mut self.block_entity_mut(pos)?.container_mut()?.items);
        let changed = self.fill_with_loot(&loot, &mut items, center(pos), opener);
        if let Some(container) = self
            .block_entity_mut(pos)
            .and_then(|entity| entity.container_mut())
        {
            container.items = items;
        }
        if changed {
            self.block_entity_changed(pos);
        }
        Some(loot.table)
    }

    pub fn fill_with_loot(
        &mut self,
        loot: &LootTable,
        items: &mut [Option<ItemStack>],
        origin: [f64; 3],
        opener: Option<&EntityParams>,
    ) -> bool {
        let table = loot_table_or_empty(&loot.table);
        let mut random = self.random.clone();
        let sequences = self.sequences.clone();
        let world_seed = self.world_seed;
        let exploring = Exploring::new(self);
        let params = LootParams {
            state: None,
            origin,
            tool: None,
            breaker: false,
            block_entity: None,
            explosion_radius: None,
            entity: opener,
            level: &exploring,
            dynamic: &[],
            container: None,
            additional_cost: false,
            enchantment: None,
        };
        let changed = if loot.seed != 0 {
            fill_items(&table, &params, &mut LegacyRandom::new(loot.seed), items)
        } else if let Some(sequence) = &table.random_sequence {
            fill_items(
                &table,
                &params,
                &mut sequences.lock().get(sequence, world_seed),
                items,
            )
        } else {
            fill_items(&table, &params, &mut random, items)
        };
        self.random = random;
        changed
    }
}
