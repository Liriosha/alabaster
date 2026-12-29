use calcite_data::{Direction, identifier};
use calcite_items::ItemStack;
use calcite_nbt::{Compound, Tag};

use super::container::LootTable;

const LOOT_TABLE: &str = "LootTable";
const LOOT_TABLE_SEED: &str = "LootTableSeed";
const HIT_DIRECTION: &str = "hit_direction";
const ITEM: &str = "item";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brushable {
    pub loot: Option<LootTable>,
    pub item: Option<ItemStack>,
    pub hit_direction: Option<Direction>,
    pub brush_count: i32,
    pub resets_at: i64,
    pub cooldown_ends_at: i64,
}

fn direction_of(tag: &Tag) -> Option<Direction> {
    let value = i32::from(tag.byte_value()?);
    Some(Direction::ALL[(value % 6).unsigned_abs() as usize])
}

impl Brushable {
    pub fn load(&self, tag: &Compound) -> Brushable {
        let table = match tag.get(LOOT_TABLE) {
            Some(Tag::String(table)) => identifier::parse(table),
            _ => None,
        };
        let loot = table.map(|table| LootTable {
            table,
            seed: tag
                .get(LOOT_TABLE_SEED)
                .and_then(Tag::long_value)
                .unwrap_or(0),
        });
        let item = if loot.is_some() {
            None
        } else {
            tag.get(ITEM).and_then(ItemStack::decode)
        };
        Brushable {
            loot,
            item,
            hit_direction: tag.get(HIT_DIRECTION).and_then(direction_of),
            ..self.clone()
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        if let Some(loot) = &self.loot {
            tag.insert(LOOT_TABLE.to_owned(), Tag::String(loot.table.clone()));
            if loot.seed != 0 {
                tag.insert(LOOT_TABLE_SEED.to_owned(), Tag::Long(loot.seed));
            }
            return;
        }
        if let Some(item) = self.item.as_ref().filter(|item| !item.is_empty()) {
            tag.insert(ITEM.to_owned(), item.encode());
        }
    }

    pub fn update_tag(&self) -> Compound {
        let mut tag = Compound::new();
        if let Some(direction) = self.hit_direction {
            tag.insert(HIT_DIRECTION.to_owned(), Tag::Byte(direction as i8));
        }
        if let Some(item) = self.item.as_ref().filter(|item| !item.is_empty()) {
            tag.insert(ITEM.to_owned(), item.encode());
        }
        tag
    }

    pub fn completion_state(&self) -> i32 {
        match self.brush_count {
            0 => 0,
            1..=2 => 1,
            3..=5 => 2,
            _ => 3,
        }
    }
}
