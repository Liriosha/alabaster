use calcite_data::potion_effects;
use calcite_nbt::Tag;

use crate::collections::{
    ATTRIBUTE_MODIFIERS, CONTAINER, CollectionTest, EffectTest, FIREWORKS, ModifierTest,
    POTION_CONTENTS, WRITABLE_BOOK, WRITTEN_BOOK, holds, nbt_of, text_of,
};
use crate::stack::ItemStack;
use crate::value::Value;

struct Effect {
    id: u32,
    amplifier: i32,
    duration: i32,
    ambient: bool,
    visible: bool,
}

fn all_effects(contents: &Value) -> Vec<Effect> {
    let base = match contents.field(0) {
        Value::Reference(potion) => potion_effects(*potion)
            .iter()
            .map(|effect| Effect {
                id: effect.effect as u32,
                amplifier: effect.amplifier,
                duration: effect.duration,
                ambient: effect.ambient,
                visible: effect.visible,
            })
            .collect(),
        _ => Vec::new(),
    };
    let custom = match contents.field(2) {
        Value::List(effects) => effects.as_slice(),
        _ => &[],
    };
    base.into_iter()
        .chain(custom.iter().map(custom_effect))
        .collect()
}

fn custom_effect(value: &Value) -> Effect {
    let details = value.field(1);
    let int = |index: usize| match details.field(index) {
        Value::Int(value) => *value,
        _ => 0,
    };
    Effect {
        id: match value.field(0) {
            Value::Reference(id) => *id,
            _ => 0,
        },
        amplifier: int(0),
        duration: int(1),
        ambient: matches!(details.field(2), Value::Bool(true)),
        visible: matches!(details.field(3), Value::Bool(true)),
    }
}

fn effect_matches(tests: &[(u32, EffectTest)], effect: &Effect) -> bool {
    tests
        .iter()
        .find(|(id, _)| *id == effect.id)
        .is_some_and(|(_, test)| {
            test.amplifier.matches(effect.amplifier)
                && test.duration.matches(effect.duration)
                && test.ambient.is_none_or(|ambient| ambient == effect.ambient)
                && test.visible.is_none_or(|visible| visible == effect.visible)
        })
}

fn component_tag(stack: &ItemStack, name: &str) -> Option<Tag> {
    let id = crate::components::id_of(name).expect("vanilla has this component");
    stack
        .get(id)
        .map(|value| crate::encode_component(id, value))
}

fn contained_items(stack: &ItemStack, name: &str) -> Option<Vec<ItemStack>> {
    let Tag::List(entries) = component_tag(stack, name)? else {
        return Some(Vec::new());
    };
    let item = |entry: &Tag| match (name, entry) {
        (CONTAINER, Tag::Compound(slot)) => slot.get("item").and_then(ItemStack::decode_template),
        _ => ItemStack::decode_template(entry),
    };
    Some(
        entries
            .iter()
            .filter_map(item)
            .filter(|stack| !stack.is_empty())
            .collect(),
    )
}

fn field_list(value: &Value, index: usize) -> &[Value] {
    match value.field(index) {
        Value::List(entries) => entries,
        _ => &[],
    }
}

fn raw_page(page: &Value) -> &Value {
    page.field(0)
}

impl CollectionTest {
    pub fn matches(&self, stack: &ItemStack) -> bool {
        let component = |name: &str| crate::components::id_of(name).and_then(|id| stack.get(id));
        match self {
            CollectionTest::Items(name, items) => contained_items(stack, name)
                .is_some_and(|contents| holds(items, &contents, |test, stack| test.matches(stack))),
            CollectionTest::Fireworks(explosions, flight) => {
                component(FIREWORKS).is_some_and(|fireworks| {
                    let duration = match fireworks.field(0) {
                        Value::Int(duration) => *duration,
                        _ => 0,
                    };
                    holds(explosions, field_list(fireworks, 1), |test, explosion| {
                        test.shape
                            .is_none_or(|shape| *explosion.field(0) == Value::Enum(shape))
                            && test
                                .twinkle
                                .is_none_or(|twinkle| *explosion.field(4) == Value::Bool(twinkle))
                            && test
                                .trail
                                .is_none_or(|trail| *explosion.field(3) == Value::Bool(trail))
                    }) && flight.matches(duration)
                })
            }
            CollectionTest::WritableBook(pages) => component(WRITABLE_BOOK).is_some_and(|book| {
                holds(pages, field_list(book, 0), |wanted, page| {
                    text_of(raw_page(page)) == *wanted
                })
            }),
            CollectionTest::WrittenBook {
                pages,
                author,
                title,
                generation,
                resolved,
            } => component(WRITTEN_BOOK).is_some_and(|book| {
                author
                    .as_ref()
                    .is_none_or(|author| text_of(book.field(1)) == *author)
                    && title
                        .as_ref()
                        .is_none_or(|title| text_of(raw_page(book.field(0))) == *title)
                    && generation.matches(match book.field(2) {
                        Value::Int(generation) => *generation,
                        _ => 0,
                    })
                    && resolved.is_none_or(|resolved| *book.field(4) == Value::Bool(resolved))
                    && holds(pages, field_list(book, 3), |wanted, page| {
                        nbt_of(raw_page(page)) == *wanted
                    })
            }),
            CollectionTest::Modifiers(modifiers) => {
                component(ATTRIBUTE_MODIFIERS).is_some_and(|entries| {
                    let entries = match entries {
                        Value::List(entries) => entries.as_slice(),
                        _ => &[],
                    };
                    holds(modifiers, entries, modifier_matches)
                })
            }
            CollectionTest::Potions(potions, effects) => {
                component(POTION_CONTENTS).is_some_and(|contents| {
                    let potion_matches = match (potions, contents.field(0)) {
                        (None, _) => true,
                        (Some(potions), Value::Reference(potion)) => potions.contains(potion),
                        (Some(_), _) => false,
                    };
                    potion_matches
                        && holds(effects, &all_effects(contents), |tests, effect| {
                            effect_matches(tests, effect)
                        })
                })
            }
        }
    }
}

fn modifier_matches(test: &ModifierTest, entry: &Value) -> bool {
    let reference = |value: &Value| match value {
        Value::Reference(id) => Some(*id),
        _ => None,
    };
    let amount = match entry.field(2) {
        Value::Double(amount) => *amount,
        _ => 0.0,
    };
    test.attributes.as_ref().is_none_or(|attributes| {
        reference(entry.field(0)).is_some_and(|id| attributes.contains(&id))
    }) && test
        .id
        .as_ref()
        .is_none_or(|id| text_of(entry.field(1)) == *id)
        && test.amount.matches(amount)
        && test
            .operation
            .is_none_or(|operation| *entry.field(3) == Value::Enum(operation))
        && test
            .slot
            .is_none_or(|slot| *entry.field(4) == Value::Enum(slot))
}
