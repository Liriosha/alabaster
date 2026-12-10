use calcite_nbt::{Compound, Tag};

use super::{Container, int_or};

const SLOTS: usize = 6;
const LAST_INTERACTED_SLOT: &str = "last_interacted_slot";
const NO_SLOT: i32 = -1;

#[derive(Clone, Debug, PartialEq)]
pub struct Bookshelf {
    pub books: Container,
    pub last_interacted: i32,
}

impl Default for Bookshelf {
    fn default() -> Bookshelf {
        Bookshelf {
            books: Container::new(SLOTS, true),
            last_interacted: NO_SLOT,
        }
    }
}

impl Bookshelf {
    pub fn load(tag: &Compound) -> Bookshelf {
        let mut bookshelf = Bookshelf::default();
        bookshelf.books.load_items(tag);
        bookshelf.last_interacted = int_or(tag, LAST_INTERACTED_SLOT, NO_SLOT);
        bookshelf
    }

    pub fn save(&self, tag: &mut Compound) {
        self.books.save(tag);
        tag.insert(
            LAST_INTERACTED_SLOT.to_owned(),
            Tag::Int(self.last_interacted),
        );
    }
}
