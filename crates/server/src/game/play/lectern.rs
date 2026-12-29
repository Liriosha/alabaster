use crate::outbox::Outbox;
use calcite_data::BlockState;
use calcite_items::{EquipmentSlot, ItemStack, item_tag};

use super::PlayListener;
use crate::game::Shared;
use crate::world::blocks::Pos;
use crate::world::interaction::{BlockUse, Outcome, is_true};

const WRITTEN_BOOK_CONTENT: &str = "minecraft:written_book_content";

const HAS_BOOK: &str = "has_book";
const LECTERN_BOOKS: &str = "minecraft:lectern_books";

impl PlayListener {
    pub(super) fn use_on_lectern(
        &mut self,
        state: BlockState,
        pos: Pos,
        slot: EquipmentSlot,
        held: Option<ItemStack>,
        commands: &Outbox,
        shared: &mut Shared,
    ) -> BlockUse {
        if is_true(state, HAS_BOOK) {
            return BlockUse::TryEmptyHand;
        }
        let Some(mut held) = held else {
            return if slot == EquipmentSlot::MainHand {
                BlockUse::Pass
            } else {
                BlockUse::TryEmptyHand
            };
        };
        if !item_tag(LECTERN_BOOKS).is_some_and(|books| books.contains(&held.item)) {
            return BlockUse::TryEmptyHand;
        }
        let mut book = held.copy_with_count(1);
        if let Some(content) = self.take_resolved_lectern_book() {
            book.set_component(WRITTEN_BOOK_CONTENT, content);
        }
        if !self.has_infinite_materials() {
            held.count -= 1;
            self.inventory
                .set_item_by_slot(slot, Some(held).filter(|stack| !stack.is_empty()));
        }
        let source = Some(self.vibration_source());
        let level = &mut shared.world.levels[self.level];
        level.place_book(pos, state, book, source);
        let mut effects = Vec::new();
        level.drain_events(&mut effects);
        self.apply_effects(commands, effects);
        BlockUse::Used(Outcome::default())
    }
}
