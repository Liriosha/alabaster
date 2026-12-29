use calcite_nbt::{Compound, Tag};

use super::{Container, bool_or};

const SLOTS: usize = 3;
const ALIGN_ITEMS_TO_BOTTOM: &str = "align_items_to_bottom";

#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    pub items: Container,
    pub align_items_to_bottom: bool,
}

impl Default for Shelf {
    fn default() -> Shelf {
        Shelf {
            items: Container::new(SLOTS, true),
            align_items_to_bottom: false,
        }
    }
}

impl Shelf {
    pub fn load(tag: &Compound) -> Shelf {
        let mut shelf = Shelf::default();
        shelf.items.load_items(tag);
        shelf.align_items_to_bottom = bool_or(tag, ALIGN_ITEMS_TO_BOTTOM, false);
        shelf
    }

    pub fn save(&self, tag: &mut Compound) {
        self.items.save(tag);
        tag.insert(
            ALIGN_ITEMS_TO_BOTTOM.to_owned(),
            Tag::Byte(i8::from(self.align_items_to_bottom)),
        );
    }
}
