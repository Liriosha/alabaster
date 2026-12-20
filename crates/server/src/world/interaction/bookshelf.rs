use std::sync::LazyLock;

use calcite_data::BlockState;
use calcite_items::ItemStack;

use super::super::Level;
use super::super::block_entities::Data;
use super::super::blocks::{Pos, UPDATE_ALL, item_named, sound_event};
use super::super::game_events::{BLOCK_CHANGE, Context};
use super::slots::selectable_slot;
use super::using::{BlockUse, Hand, Outcome};
use super::{Effect, facing, is_true, with_bool};

const ROWS: i32 = 2;
const COLUMNS: i32 = 3;
const BOOKS: &str = "minecraft:bookshelf_books";
const SLOT_PROPERTIES: [&str; 6] = [
    "slot_0_occupied",
    "slot_1_occupied",
    "slot_2_occupied",
    "slot_3_occupied",
    "slot_4_occupied",
    "slot_5_occupied",
];

static ENCHANTED_BOOK: LazyLock<u32> = LazyLock::new(|| item_named("minecraft:enchanted_book"));

fn hit_slot(state: BlockState, pos: Pos, hand: &Hand) -> Option<usize> {
    selectable_slot(facing(state)?, pos, hand.face, hand.location, ROWS, COLUMNS)
}

fn sound(book: &ItemStack, enchanted: &str, plain: &str) -> u32 {
    sound_event(if book.item == *ENCHANTED_BOOK {
        enchanted
    } else {
        plain
    })
}

impl Level {
    fn bookshelf_books_mut(
        &mut self,
        pos: Pos,
    ) -> Option<&mut super::super::block_entities::Bookshelf> {
        match &mut self.block_entity_mut(pos)?.data {
            Data::Bookshelf(bookshelf) => Some(bookshelf),
            _ => None,
        }
    }

    pub(in crate::world) fn set_book(&mut self, pos: Pos, slot: usize, book: Option<ItemStack>) {
        let Some(bookshelf) = self.bookshelf_books_mut(pos) else {
            return;
        };
        bookshelf.books.items[slot] = book;
        bookshelf.last_interacted = slot as i32;
        let occupied: Vec<bool> = bookshelf
            .books
            .items
            .iter()
            .map(|book| book.as_ref().is_some_and(|book| !book.is_empty()))
            .collect();
        let Some(entity) = self.block_entity(pos) else {
            return;
        };
        let mut state = entity.state;
        for (property, occupied) in SLOT_PROPERTIES.iter().zip(occupied) {
            state = with_bool(state, property, occupied);
        }
        self.set_block(pos, state, UPDATE_ALL);
        self.block_game_event(BLOCK_CHANGE, pos, Context::of(None, Some(state)));
    }

    pub(in crate::world) fn bookshelf_signal(&self, pos: Pos) -> i32 {
        match self.block_entity(pos).map(|entity| &entity.data) {
            Some(Data::Bookshelf(bookshelf)) => bookshelf.last_interacted + 1,
            _ => 0,
        }
    }
}

pub fn shelve_book(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    if level.bookshelf_books_mut(pos).is_none() {
        return BlockUse::Pass;
    }
    let Some(book) = hand.held.filter(|_| hand.holds_tagged(BOOKS)) else {
        return BlockUse::TryEmptyHand;
    };
    let Some(slot) = hit_slot(state, pos, hand) else {
        return BlockUse::Pass;
    };
    if is_true(state, SLOT_PROPERTIES[slot]) {
        return BlockUse::TryEmptyHand;
    }
    let event = sound(
        book,
        "minecraft:block.chiseled_bookshelf.insert.enchanted",
        "minecraft:block.chiseled_bookshelf.insert",
    );
    level.set_book(pos, slot, Some(book.transmute_copy(book.item, 1)));
    level.play_sound(event, pos, 1.0, 1.0);
    level.drain_events(effects);
    BlockUse::Used(Outcome {
        item_used: Some(book.item),
        consumes_held: true,
        ..Outcome::default()
    })
}

pub fn take_book(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    let Some(bookshelf) = level.bookshelf_books_mut(pos) else {
        return BlockUse::Pass;
    };
    let Some(slot) = hit_slot(state, pos, hand) else {
        return BlockUse::Pass;
    };
    if !is_true(state, SLOT_PROPERTIES[slot]) {
        return BlockUse::Consumed;
    }
    let book = bookshelf.books.items[slot]
        .take()
        .filter(|book| !book.is_empty());
    if book.is_some() {
        level.set_book(pos, slot, None);
    }
    let event = match &book {
        Some(book) => sound(
            book,
            "minecraft:block.chiseled_bookshelf.pickup.enchanted",
            "minecraft:block.chiseled_bookshelf.pickup",
        ),
        None => sound_event("minecraft:block.chiseled_bookshelf.pickup"),
    };
    level.play_sound(event, pos, 1.0, 1.0);
    level.block_game_event(BLOCK_CHANGE, pos, Context::of(hand.source, None));
    level.drain_events(effects);
    BlockUse::Used(Outcome {
        gives: book,
        ..Outcome::default()
    })
}
