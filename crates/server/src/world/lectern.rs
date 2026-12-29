use calcite_data::{BlockState, Direction, registry};
use calcite_items::{ItemStack, Value};

use super::Level;
use super::block_entities::{
    Data, Lectern, clamp_page, page_count, resolve_book, unresolved_written,
};
use super::blocks::{Pos, UPDATE_ALL};
use super::game_events::{BLOCK_CHANGE, Context, Source};
use super::interaction::{facing, is_true, with_bool};

const POWERED: &str = "powered";
const HAS_BOOK: &str = "has_book";
const PAGE_CHANGE_TICKS: i32 = 2;
const PAGE_TURN_EVENT: i32 = 1043;
const BOOK_PUT: &str = "minecraft:item.book.put";
const SOUND_EVENTS: &str = "minecraft:sound_event";
const DROP_OFFSET: f64 = 0.25;

fn sound(name: &str) -> u32 {
    registry(SOUND_EVENTS)
        .and_then(|events| events.id_of(name))
        .expect("vanilla has the lectern sounds") as u32
}

impl Level {
    pub fn lectern(&self, pos: Pos) -> Option<&Lectern> {
        match &self.block_entity(pos)?.data {
            Data::Lectern(lectern) => Some(lectern),
            _ => None,
        }
    }

    fn lectern_mut(&mut self, pos: Pos) -> Option<&mut Lectern> {
        match &mut self.block_entity_mut(pos)?.data {
            Data::Lectern(lectern) => Some(lectern),
            _ => None,
        }
    }

    pub(in crate::world) fn lectern_loaded(&mut self, pos: Pos) {
        if self
            .lectern(pos)
            .and_then(|lectern| lectern.book.as_ref())
            .is_some_and(unresolved_written)
        {
            self.unresolved_lecterns.push(pos);
            self.follow_ups.note_block_text();
        }
    }

    pub fn set_lectern_book_content(&mut self, pos: Pos, component: &str, content: Value) {
        if let Some(book) = self
            .lectern_mut(pos)
            .and_then(|lectern| lectern.book.as_mut())
        {
            book.set_component(component, content);
        }
    }

    pub fn place_book(
        &mut self,
        pos: Pos,
        state: BlockState,
        mut book: ItemStack,
        source: Option<Source>,
    ) {
        resolve_book(&mut book);
        let Some(lectern) = self.lectern_mut(pos) else {
            return;
        };
        lectern.page_count = page_count(Some(&book));
        lectern.book = Some(book);
        lectern.page = 0;
        self.block_entity_changed(pos);
        self.reset_book_state(pos, state, true, source);
        self.play_sound(sound(BOOK_PUT), pos, 1.0, 1.0);
    }

    pub fn take_book(&mut self, pos: Pos) -> Option<ItemStack> {
        let lectern = self.lectern_mut(pos)?;
        let book = lectern.book.take();
        lectern.page = 0;
        lectern.page_count = 0;
        let state = self.block(pos);
        self.reset_book_state(pos, state, false, None);
        self.block_entity_changed(pos);
        book
    }

    pub fn set_lectern_page(&mut self, pos: Pos, page: i32) {
        let Some(lectern) = self.lectern_mut(pos) else {
            return;
        };
        let page = clamp_page(page, lectern.page_count);
        if page == lectern.page {
            return;
        }
        lectern.page = page;
        self.block_entity_changed(pos);
        let state = self.block(pos);
        self.change_powered(pos, state, true);
        self.schedule_tick(pos, state.block(), PAGE_CHANGE_TICKS);
        self.level_event(PAGE_TURN_EVENT, pos, 0);
    }

    pub(in crate::world) fn lectern_tick(&mut self, state: BlockState, pos: Pos) {
        self.change_powered(pos, state, false);
    }

    pub(in crate::world) fn lectern_removed(&mut self, state: BlockState, pos: Pos) {
        if is_true(state, POWERED) {
            self.update_below(pos, state);
        }
    }

    pub(in crate::world) fn lectern_pre_remove(&mut self, pos: Pos, state: BlockState) {
        if !is_true(state, HAS_BOOK) {
            return;
        }
        let Some(book) = self.lectern(pos).and_then(|lectern| lectern.book.clone()) else {
            return;
        };
        let [x, y, z] = pos;
        let (step_x, step_z) = match facing(state) {
            Some(Direction::East) => (1.0, 0.0),
            Some(Direction::West) => (-1.0, 0.0),
            Some(Direction::South) => (0.0, 1.0),
            Some(Direction::North) => (0.0, -1.0),
            _ => (0.0, 0.0),
        };
        let position = [
            f64::from(x) + 0.5 + DROP_OFFSET * step_x,
            f64::from(y + 1),
            f64::from(z) + 0.5 + DROP_OFFSET * step_z,
        ];
        self.drop_item(position, book);
    }

    fn reset_book_state(
        &mut self,
        pos: Pos,
        state: BlockState,
        has_book: bool,
        source: Option<Source>,
    ) {
        let changed = with_bool(with_bool(state, POWERED, false), HAS_BOOK, has_book);
        self.set_block(pos, changed, UPDATE_ALL);
        self.block_game_event(BLOCK_CHANGE, pos, Context::of(source, Some(changed)));
        self.update_below(pos, state);
    }

    fn change_powered(&mut self, pos: Pos, state: BlockState, powered: bool) {
        self.set_block(pos, with_bool(state, POWERED, powered), UPDATE_ALL);
        self.update_below(pos, state);
    }

    fn update_below(&mut self, pos: Pos, state: BlockState) {
        let orientation =
            self.initial_orientation(facing(state).map(Direction::opposite), Some(Direction::Up));
        self.update_neighbors_oriented(Direction::Down.relative(pos), state.block(), orientation);
    }
}
