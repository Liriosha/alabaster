use calcite_data::identifier;
use calcite_items::{ItemStack, Stored, Value, component_id, decode_component, encode_component};
use calcite_nbt::{Compound, Tag};

use super::Container;
use super::components::{Collected, ItemView};
use super::container::{LootTable, contents, copy_into};

const SHERDS: &str = "sherds";
const ITEM: &str = "item";
const LOOT_TABLE: &str = "LootTable";
const LOOT_TABLE_SEED: &str = "LootTableSeed";
const POT_DECORATIONS: &str = "minecraft:pot_decorations";
const CONTAINER: &str = "minecraft:container";
const SIDES_IN_DROP_ORDER: [&str; 4] = ["left", "back", "front", "right"];

#[derive(Clone, Debug, PartialEq)]
pub struct DecoratedPot {
    pub sherds: Compound,
    pub contents: Container,
}

impl Default for DecoratedPot {
    fn default() -> DecoratedPot {
        DecoratedPot {
            sherds: Compound::new(),
            contents: Container::new(1, false),
        }
    }
}

impl DecoratedPot {
    pub fn load(tag: &Compound) -> DecoratedPot {
        let mut pot = DecoratedPot::default();
        if let Some(Tag::Compound(sherds)) = tag.get(SHERDS)
            && let Some((id, value)) = decorations(sherds)
            && let Tag::Compound(normalized) = encode_component(id, &value)
        {
            pot.sherds = normalized;
        }
        let table = match tag.get(LOOT_TABLE) {
            Some(Tag::String(table)) => identifier::parse(table),
            _ => None,
        };
        match table {
            Some(table) => {
                let seed = tag
                    .get(LOOT_TABLE_SEED)
                    .and_then(Tag::long_value)
                    .unwrap_or(0);
                pot.contents.loot = Some(LootTable { table, seed });
            }
            None => pot.contents.items[0] = tag.get(ITEM).and_then(ItemStack::decode),
        }
        pot
    }

    pub fn save(&self, tag: &mut Compound) {
        if !self.sherds.is_empty() {
            tag.insert(SHERDS.to_owned(), Tag::Compound(self.sherds.clone()));
        }
        if let Some(loot) = &self.contents.loot {
            tag.insert(LOOT_TABLE.to_owned(), Tag::String(loot.table.clone()));
            if loot.seed != 0 {
                tag.insert(LOOT_TABLE_SEED.to_owned(), Tag::Long(loot.seed));
            }
            return;
        }
        if let Some(item) = self.item().filter(|item| !item.is_empty()) {
            tag.insert(ITEM.to_owned(), item.encode());
        }
    }

    pub fn item(&self) -> Option<&ItemStack> {
        self.contents.items[0].as_ref()
    }

    pub fn apply_implicit(&mut self, view: &mut ItemView) {
        self.sherds = match view.get_tag(POT_DECORATIONS) {
            Some(Tag::Compound(sherds)) => sherds,
            _ => Compound::new(),
        };
        let mut item = [None];
        copy_into(view, &mut item);
        self.contents.items[0] = item[0].take();
    }

    pub fn decorations(&self) -> Option<(u16, Value)> {
        decorations(&self.sherds)
    }

    pub fn collect_implicit(&self, out: &mut Collected) {
        out.set(POT_DECORATIONS, self.decorations().map(|(_, value)| value));
        out.set(CONTAINER, contents(&self.contents.items));
    }

    pub fn sherd_drops(&self) -> Vec<ItemStack> {
        SIDES_IN_DROP_ORDER
            .iter()
            .filter_map(|side| self.sherds.get(side))
            .filter_map(ItemStack::decode_template)
            .collect()
    }
}

fn decorations(sherds: &Compound) -> Option<(u16, Value)> {
    let id = component_id(POT_DECORATIONS)?;
    let value =
        decode_component(&Stored, id, &Tag::Compound(sherds.clone())).result_or_partial()?;
    Some((id, value))
}
