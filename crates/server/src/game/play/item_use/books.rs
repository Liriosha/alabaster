use calcite_data::recipes;
use calcite_items::{EquipmentSlot, ItemStack, Value};
use calcite_protocol::play;

use super::{Held, Swing, UseOrigin, UseResult};
use crate::game::play::PlayListener;
use crate::game::play::placing::hand_slot;
use crate::game::send;
use crate::game::text::Text;
use crate::log;
use crate::text_filter::FilteredText;

const WRITTEN_BOOK_CONTENT: &str = "minecraft:written_book_content";
const WRITABLE_BOOK_CONTENT: &str = "minecraft:writable_book_content";
const WRITTEN_BOOK: &str = "minecraft:written_book";
const ITEMS: &str = "minecraft:item";
const RECIPES: &str = "minecraft:recipes";
const PAGES: usize = 3;
const RESOLVED: usize = 4;
const MAIN_HAND: i32 = 0;
const OFF_HAND: i32 = 1;

const SUCCESS: UseResult = UseResult::Success {
    swing: Swing::Predicted,
    held: Held::Same,
};

impl PlayListener {
    pub(super) fn open_written_book(
        &mut self,
        stack: &mut ItemStack,
        slot: EquipmentSlot,
        origin: &mut UseOrigin,
    ) -> UseResult {
        if stack.component(WRITTEN_BOOK_CONTENT).is_some() {
            if let Some(book) = origin.book.take() {
                stack.set_component(WRITTEN_BOOK_CONTENT, book.content);
                self.inventory.set_item_by_slot(slot, Some(stack.clone()));
                if book.pages_resolved {
                    self.broadcast_inventory(
                        origin.commands,
                        origin.shared,
                        origin.scores.board,
                        origin.announcements,
                    );
                }
            }
            let hand = if slot == EquipmentSlot::OffHand {
                OFF_HAND
            } else {
                MAIN_HAND
            };
            send(origin.commands, play::open_book(hand));
        }
        self.award_item_used(stack.item, origin.commands, origin.scores);
        SUCCESS
    }

    pub(super) fn open_writable_book(
        &mut self,
        stack: &ItemStack,
        origin: &mut UseOrigin,
    ) -> UseResult {
        self.award_item_used(stack.item, origin.commands, origin.scores);
        SUCCESS
    }

    pub(super) fn read_knowledge_book(
        &mut self,
        stack: &mut ItemStack,
        origin: &mut UseOrigin,
    ) -> UseResult {
        let names: Vec<String> = match stack.component(RECIPES) {
            Some(Value::List(names)) => names
                .iter()
                .filter_map(|name| match name {
                    Value::String(name) => Some(name.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let item = stack.item;
        stack.consume(1, self.has_infinite_materials());
        if names.is_empty() {
            return UseResult::Fail;
        }
        let data = recipes();
        let mut recipes = Vec::with_capacity(names.len());
        for name in &names {
            let Some(id) = data.id_of(name) else {
                log::error(&format!("Invalid recipe: {}", recipe_key(name)));
                return UseResult::Fail;
            };
            recipes.push(id);
        }
        self.award_recipes(
            origin.commands,
            origin.shared,
            origin.scores.board,
            &recipes,
            origin.announcements,
        );
        self.award_item_used(item, origin.commands, origin.scores);
        SUCCESS
    }
}

fn recipe_key(name: &str) -> String {
    format!("ResourceKey[minecraft:recipe / {name}]")
}

pub struct ResolvedBook {
    pub content: Value,
    pub pages_resolved: bool,
}

pub struct UnresolvedBook(Vec<Value>);

impl UnresolvedBook {
    pub fn of(stack: &ItemStack) -> Option<UnresolvedBook> {
        match stack.component(WRITTEN_BOOK_CONTENT)? {
            Value::Record(fields) if !matches!(fields.get(RESOLVED), Some(Value::Bool(true))) => {
                Some(UnresolvedBook(fields.clone()))
            }
            _ => None,
        }
    }

    pub fn pages(&self) -> &[Value] {
        match &self.0[PAGES] {
            Value::List(pages) => pages,
            _ => &[],
        }
    }

    pub fn resolved(mut self, pages: Vec<Value>) -> Value {
        self.0[PAGES] = Value::List(pages);
        self.marked_resolved()
    }

    pub fn marked_resolved(mut self) -> Value {
        self.0[RESOLVED] = Value::Bool(true);
        Value::Record(self.0)
    }
}

fn filterable(text: &FilteredText, filtering: bool, wrap: impl Fn(String) -> Value) -> Value {
    if filtering {
        return Value::Record(vec![wrap(text.filtered_or_empty()), Value::Absent]);
    }
    let filtered = if text.is_filtered() {
        wrap(text.filtered_or_empty())
    } else {
        Value::Absent
    };
    Value::Record(vec![wrap(text.raw.clone()), filtered])
}

impl PlayListener {
    pub fn edit_book(
        &mut self,
        slot: usize,
        pages: Vec<FilteredText>,
        title: Option<FilteredText>,
    ) {
        let filtering = self.information.text_filtering;
        let Some(stack) = self
            .inventory
            .get(slot)
            .filter(|stack| stack.component(WRITABLE_BOOK_CONTENT).is_some())
        else {
            return;
        };
        let Some(title) = title else {
            let mut updated = stack.clone();
            let pages = pages
                .iter()
                .map(|page| filterable(page, filtering, Value::String))
                .collect();
            updated.set_component(
                WRITABLE_BOOK_CONTENT,
                Value::Record(vec![Value::List(pages)]),
            );
            self.inventory.set(slot, Some(updated));
            return;
        };
        let item = calcite_data::registry(ITEMS)
            .and_then(|items| items.id_of(WRITTEN_BOOK))
            .expect("vanilla has the written book") as u32;
        let mut written = stack.transmute_copy(item, stack.count);
        written.remove_component(WRITABLE_BOOK_CONTENT);
        let pages = pages
            .iter()
            .map(|page| {
                filterable(page, filtering, |page| {
                    Value::Nbt(Text::literal(&page).into_tag())
                })
            })
            .collect();
        written.set_component(
            WRITTEN_BOOK_CONTENT,
            Value::Record(vec![
                filterable(&title, filtering, Value::String),
                Value::String(self.profile.name.clone()),
                Value::Int(0),
                Value::List(pages),
                Value::Bool(true),
            ]),
        );
        self.inventory.set(slot, Some(written));
    }

    pub fn set_lectern_book(&mut self, content: Option<Value>) {
        self.item_use.lectern_book = content;
    }

    pub fn take_resolved_lectern_book(&mut self) -> Option<Value> {
        self.item_use.lectern_book.take()
    }

    pub fn unresolved_book(&self, hand: i32) -> Option<UnresolvedBook> {
        UnresolvedBook::of(self.inventory.item_by_slot(hand_slot(hand))?)
    }
}
