use crate::outbox::Outbox;
use calcite_data::{BlockState, Property};
use calcite_items::{ItemStack, Value};
use calcite_nbt::Tag;
use calcite_protocol::play;

use super::PlayListener;
use crate::game::text::Text;
use crate::game::{Shared, send};
use crate::world::blocks::{Pos, UPDATE_CLIENTS, UPDATE_KNOWN_SHAPE};

const DEBUG_STICK_STATE: &str = "minecraft:debug_stick_state";
const MESSAGES: &str = "item.minecraft.debug_stick";

impl PlayListener {
    pub(super) fn debug_stick(
        &mut self,
        stack: &mut ItemStack,
        pos: Pos,
        cycle: bool,
        commands: &Outbox,
        shared: &mut Shared,
    ) -> bool {
        if !self.can_use_game_master_blocks(shared) {
            return false;
        }
        let level = &mut shared.world.levels[self.level];
        let state = level.block(pos);
        let block = state.block();
        let properties: Vec<Property> = block.properties().collect();
        if properties.is_empty() {
            debug_message(
                commands,
                "empty",
                vec![Tag::String(block.name().to_owned())],
            );
            return false;
        }
        let Some(Value::Map(chosen)) = stack.component(DEBUG_STICK_STATE).cloned() else {
            return false;
        };
        let current = chosen
            .iter()
            .find(|(key, _)| matches!(key, Value::Reference(id) if *id == u32::from(block.id())))
            .and_then(|(_, name)| match name {
                Value::String(name) => block.property(name),
                _ => None,
            });
        let backward = self.shift_key_down();
        if cycle {
            let property = current.unwrap_or(properties[0]);
            let cycled = cycle_state(state, property, backward);
            level.set_block(pos, cycled, UPDATE_CLIENTS | UPDATE_KNOWN_SHAPE);
            debug_message(
                commands,
                "update",
                vec![
                    Tag::String(property.name().to_owned()),
                    Tag::String(value_name(cycled, property)),
                ],
            );
        } else {
            let property = relative(&properties, current, backward);
            let mut chosen = chosen;
            let entry = (
                Value::Reference(u32::from(block.id())),
                Value::String(property.name().to_owned()),
            );
            match chosen.iter_mut().find(|(key, _)| *key == entry.0) {
                Some(existing) => *existing = entry,
                None => chosen.push(entry),
            }
            stack.set_component(DEBUG_STICK_STATE, Value::Map(chosen));
            debug_message(
                commands,
                "select",
                vec![
                    Tag::String(property.name().to_owned()),
                    Tag::String(value_name(state, property)),
                ],
            );
        }
        true
    }
}

fn debug_message(commands: &Outbox, kind: &str, args: Vec<Tag>) {
    send(
        commands,
        play::system_chat(
            &Text::translatable(&format!("{MESSAGES}.{kind}"), args).into_tag(),
            true,
        ),
    );
}

fn value_name(state: BlockState, property: Property) -> String {
    state
        .value(property)
        .map_or_else(String::new, |value| property.values()[value].to_owned())
}

fn cycle_state(state: BlockState, property: Property, backward: bool) -> BlockState {
    let count = property.values().len();
    let current = state.value(property).unwrap_or(0);
    let next = if backward {
        (current + count - 1) % count
    } else {
        (current + 1) % count
    };
    state.with(property, next).unwrap_or(state)
}

fn relative(properties: &[Property], current: Option<Property>, backward: bool) -> Property {
    let index =
        current.and_then(|current| properties.iter().position(|property| *property == current));
    match (index, backward) {
        (Some(index), false) => properties[(index + 1) % properties.len()],
        (None, false) => properties[0],
        (Some(0) | None, true) => properties[properties.len() - 1],
        (Some(index), true) => properties[index - 1],
    }
}
