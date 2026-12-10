use std::cell::RefCell;

use calcite_data::BlockState;
use calcite_items::{ItemStack, Value};
use calcite_nbt::{Compound, Tag, compounds_match};

use super::mining::holder_set_contains;
use super::{ADVENTURE, PlayListener, SPECTATOR};
use crate::world::Level;
use crate::world::block_entities::BlockEntity;
use crate::world::blocks::Pos;

pub const CAN_BREAK: &str = "minecraft:can_break";
const CAN_PLACE_ON: &str = "minecraft:can_place_on";
const REMEMBERED: usize = 64;

struct Seen {
    level: String,
    pos: Pos,
    saved: Compound,
}

struct Checked {
    predicates: Value,
    state: BlockState,
    seen: Option<Seen>,
    allowed: bool,
}

#[derive(Default)]
pub struct AdventureChecks(RefCell<Vec<Checked>>);

impl Checked {
    fn is_same_block(&self, state: BlockState, level: &Level, pos: Pos) -> bool {
        if self.state != state {
            return false;
        }
        let Some(seen) = &self.seen else {
            return true;
        };
        let Some(entity) = level.block_entity(pos) else {
            return false;
        };
        let still_there = (level.name == seen.level && level.block(seen.pos) == self.state)
            .then(|| level.block_entity(seen.pos))
            .flatten()
            .map(BlockEntity::save_without_metadata);
        entity.save_without_metadata() == still_there.unwrap_or_else(|| seen.saved.clone())
    }
}

impl AdventureChecks {
    pub fn carried(&self) -> AdventureChecks {
        AdventureChecks(RefCell::new(self.0.take()))
    }

    fn allows(&self, predicates: &Value, level: &Level, pos: Pos) -> bool {
        let state = level.block(pos);
        let mut checked = self.0.borrow_mut();
        let known = checked
            .iter()
            .position(|check| check.predicates == *predicates);
        if let Some(check) = known.map(|index| &checked[index])
            && check.is_same_block(state, level, pos)
        {
            return check.allowed;
        }
        let (allowed, by_nbt) = evaluate(predicates, level, pos, state);
        let seen = by_nbt
            .then(|| level.block_entity(pos))
            .flatten()
            .map(|entity| Seen {
                level: level.name.clone(),
                pos,
                saved: entity.save_without_metadata(),
            });
        match known {
            Some(index) => {
                let check = &mut checked[index];
                (check.state, check.seen, check.allowed) = (state, seen, allowed);
            }
            None => {
                if checked.len() == REMEMBERED {
                    checked.remove(0);
                }
                checked.push(Checked {
                    predicates: predicates.clone(),
                    state,
                    seen,
                    allowed,
                });
            }
        }
        allowed
    }
}

fn evaluate(predicates: &Value, level: &Level, pos: Pos, state: BlockState) -> (bool, bool) {
    let Value::List(predicates) = predicates else {
        return (false, false);
    };
    for predicate in predicates {
        if !state_matches(predicate, state) {
            continue;
        }
        match predicate.field(2) {
            Value::Nbt(Tag::Compound(nbt)) => {
                if level
                    .block_entity(pos)
                    .is_some_and(|entity| compounds_match(nbt, &entity.save_with_full_metadata()))
                {
                    return (true, true);
                }
            }
            _ => return (true, false),
        }
    }
    (false, false)
}

fn state_matches(predicate: &Value, state: BlockState) -> bool {
    let blocks = predicate.field(0);
    if !blocks.is_absent() && !holder_set_contains(blocks, state) {
        return false;
    }
    match predicate.field(1) {
        Value::Map(properties) => properties
            .iter()
            .all(|(name, expected)| property_matches(state, name, expected)),
        _ => true,
    }
}

fn bound(value: &Value) -> Option<&str> {
    match value {
        Value::String(bound) => Some(bound.as_str()),
        _ => None,
    }
}

fn property_matches(state: BlockState, name: &Value, expected: &Value) -> bool {
    let Value::String(name) = name else {
        return false;
    };
    let Some((values, actual)) = state.block().property(name).and_then(|property| {
        state
            .value(property)
            .map(|value| (property.values(), value))
    }) else {
        return false;
    };
    match expected {
        Value::Choice(0, exact) => {
            bound(exact).is_some_and(|exact| calcite_loot::value_is(values, actual, exact))
        }
        Value::Choice(_, range) => {
            calcite_loot::value_within(values, actual, bound(range.field(0)), bound(range.field(1)))
        }
        _ => false,
    }
}

pub fn predicates_allow(predicates: &Value, level: &Level, pos: Pos) -> bool {
    evaluate(predicates, level, pos, level.block(pos)).0
}

impl PlayListener {
    fn adventure_allows(
        &self,
        stack: &ItemStack,
        component: &str,
        level: &Level,
        pos: Pos,
    ) -> bool {
        stack
            .component(component)
            .is_some_and(|predicates| self.interaction.adventure.allows(predicates, level, pos))
    }

    pub(super) fn block_action_restricted(&self, level: &Level, pos: Pos) -> bool {
        match self.game_mode {
            SPECTATOR => true,
            ADVENTURE => self
                .main_hand()
                .is_none_or(|stack| !self.adventure_allows(stack, CAN_BREAK, level, pos)),
            _ => false,
        }
    }

    pub(in crate::game) fn may_break_with(
        &self,
        stack: &ItemStack,
        level: &Level,
        pos: Pos,
    ) -> bool {
        self.game_mode != ADVENTURE || self.adventure_allows(stack, CAN_BREAK, level, pos)
    }

    pub(super) fn may_place_on(&self, stack: &ItemStack, level: &Level, pos: Pos) -> bool {
        self.game_mode < ADVENTURE || self.adventure_allows(stack, CAN_PLACE_ON, level, pos)
    }
}
