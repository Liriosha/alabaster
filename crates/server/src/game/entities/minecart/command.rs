use calcite_data::entity_data_ids::{
    MINECART_COMMAND_BLOCK_DATA_ID_COMMAND_NAME, MINECART_COMMAND_BLOCK_DATA_ID_LAST_OUTPUT,
};
use calcite_nbt::{Compound, Tag};
use calcite_protocol::play::EntityValue;

use super::{state, state_mut};
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::world::block_entities::{BaseCommandBlock, Perform};

const COMMAND_NAME: u8 = MINECART_COMMAND_BLOCK_DATA_ID_COMMAND_NAME;
const LAST_OUTPUT: u8 = MINECART_COMMAND_BLOCK_DATA_ID_LAST_OUTPUT;
const ACTIVATION_DELAY: i32 = 4;

pub struct CartCommand {
    pub command: String,
    pub track_output: bool,
    pub position: [f64; 3],
    pub rotation: [f32; 2],
}

pub fn load(entity: &mut Entity, tag: &Compound) {
    let Some(cart) = state_mut(entity) else {
        return;
    };
    let Some(command) = cart.command.as_mut() else {
        return;
    };
    **command = BaseCommandBlock::load(tag);
    sync(entity);
}

pub fn save(entity: &Entity, put: &mut impl FnMut(&str, Tag)) {
    let Some(command) = state(entity).and_then(|cart| cart.command.as_ref()) else {
        return;
    };
    let mut tag = Compound::new();
    command.save(&mut tag);
    for (key, value) in tag.iter() {
        put(key, value.clone());
    }
}

pub fn activate(
    entity: &mut Entity,
    powered: bool,
    game_time: i64,
    enabled: bool,
    effects: &mut Vec<Effect>,
) {
    let (tick_count, position, [y_rot, x_rot]) = (
        entity.tick_count,
        entity.body.position,
        entity.body.rotation,
    );
    let Some(cart) = state_mut(entity) else {
        return;
    };
    if !powered || tick_count - cart.last_activated < ACTIVATION_DELAY {
        return;
    }
    cart.last_activated = tick_count;
    let Some(command) = cart.command.as_mut() else {
        return;
    };
    if let Perform::Run = command.start_perform(game_time, enabled) {
        effects.push(Effect::CartCommand(Box::new(CartCommand {
            command: command.command.clone(),
            track_output: command.track_output,
            position,
            rotation: [y_rot, x_rot],
        })));
    }
}

pub fn finish(entity: &mut Entity, successes: i32, output: Option<Tag>, game_time: i64) {
    let updated = state_mut(entity)
        .and_then(|cart| cart.command.as_mut())
        .is_some_and(|command| command.finish_perform(successes, output, game_time));
    if updated {
        sync(entity);
    }
}

pub fn edit(entity: &mut Entity, command: &str, track_output: bool, enabled: bool) -> bool {
    let Some(base) = state_mut(entity).and_then(|cart| cart.command.as_mut()) else {
        return false;
    };
    base.command = command.to_owned();
    base.success_count = 0;
    base.track_output = track_output;
    if !track_output {
        base.last_output = None;
    }
    if enabled {
        sync(entity);
    }
    true
}

fn sync(entity: &mut Entity) {
    let Some(command) = state(entity).and_then(|cart| cart.command.as_ref()) else {
        return;
    };
    let (name, output) = (command.command.clone(), command.last_output_or_empty());
    let wire = |index| match entity.data.initial(index) {
        EntityValue::Text(wire, _) | EntityValue::Component(wire, _) => *wire,
        _ => 0,
    };
    let (name_wire, output_wire) = (wire(COMMAND_NAME), wire(LAST_OUTPUT));
    entity
        .data
        .set(COMMAND_NAME, EntityValue::Text(name_wire, name));
    entity
        .data
        .set(LAST_OUTPUT, EntityValue::Component(output_wire, output));
}
