use calcite_data::BlockState;
use calcite_nbt::Compound;

use super::super::nbt_path::compounds_match;
use super::parser::{BlockInput, BlockPredicate, property_value};
use crate::game::problem_tree;
use crate::log;
use crate::world::Level;
use crate::world::block_entities::Loading;
use crate::world::blocks::{Pos, UPDATE_KNOWN_SHAPE};

const PLACE_PROBLEMS: &str =
    "[net.minecraft.commands.arguments.blocks.BlockInput] Serialization errors:";

impl BlockInput {
    pub fn air() -> BlockInput {
        BlockInput {
            state: BlockState::AIR,
            properties: Vec::new(),
            nbt: None,
        }
    }

    pub fn test(&self, level: &Level, pos: Pos) -> bool {
        let state = level.block(pos);
        if state.block() != self.state.block() {
            return false;
        }
        if self
            .properties
            .iter()
            .any(|&property| state.value(property) != self.state.value(property))
        {
            return false;
        }
        nbt_matches(self.nbt.as_ref(), level, pos)
    }

    pub fn place(&self, level: &mut Level, pos: Pos, flags: u32) -> bool {
        let shaped = if flags & UPDATE_KNOWN_SHAPE != 0 {
            self.state
        } else {
            level.update_from_neighbour_shapes_ticking(self.state, pos)
        };
        let state = if shaped.is_air() { self.state } else { shaped };
        let mut affected =
            level.set_block(pos, self.overwrite_with_defined_properties(state), flags);
        if let Some(nbt) = &self.nbt
            && let Some(entity) = level.block_entity_mut(pos)
        {
            let before = entity.save_without_metadata();
            let problems = entity.load_problems(nbt);
            entity.load(nbt, Loading::InLevel);
            let changed = entity.save_without_metadata() != before;
            level.loaded_in_level(pos);
            if changed {
                affected = true;
                level.block_entity_changed(pos);
                level.send_block_updated(pos);
            }
            if !problems.is_empty() {
                log::warn(&format!(
                    "{PLACE_PROBLEMS}
{}",
                    problem_tree("", &problems)
                ));
            }
        }
        affected
    }

    fn overwrite_with_defined_properties(&self, state: BlockState) -> BlockState {
        if state == self.state {
            return state;
        }
        self.properties.iter().fold(state, |state, &property| {
            self.state
                .value(property)
                .and_then(|value| state.with(property, value))
                .unwrap_or(state)
        })
    }
}

impl BlockPredicate {
    pub fn test(&self, level: &Level, pos: Pos) -> bool {
        let (entries, properties, nbt) = match self {
            BlockPredicate::Block(input) => return input.test(level, pos),
            BlockPredicate::Tag {
                entries,
                properties,
                nbt,
            } => (entries, properties, nbt),
        };
        let state = level.block(pos);
        if !entries.contains(&u32::from(state.block().id())) {
            return false;
        }
        for (key, raw) in properties {
            let Some(property) = state.block().property(key) else {
                return false;
            };
            if property_value(property, raw)
                .is_none_or(|value| state.value(property) != Some(value))
            {
                return false;
            }
        }
        nbt_matches(nbt.as_ref(), level, pos)
    }
}

fn nbt_matches(nbt: Option<&Compound>, level: &Level, pos: Pos) -> bool {
    let Some(nbt) = nbt else {
        return true;
    };
    level
        .block_entity(pos)
        .is_some_and(|entity| compounds_match(nbt, &entity.save_with_full_metadata()))
}
