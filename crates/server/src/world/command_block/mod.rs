mod editing;
mod tick;

use calcite_data::BlockState;

use super::Level;
use super::block_entities::{CommandBlock, Data};
use super::blocks::Pos;
use super::interaction::{facing, is_true};

pub use editing::CommandEdit;
pub use tick::{CommandOutcome, CommandRequest};

const COMMAND_BLOCK: &str = "minecraft:command_block";
const REPEATING: &str = "minecraft:repeating_command_block";
const CHAIN: &str = "minecraft:chain_command_block";
const CONDITIONAL: &str = "conditional";
const DELAY: i32 = 1;

#[derive(Clone, Copy, Default)]
pub struct CommandBlockRules {
    pub enabled: bool,
    pub max_sequence: i32,
}

#[derive(Default)]
pub struct CommandBlocks {
    pub rules: CommandBlockRules,
    running: Option<tick::TickRun>,
    request: Option<CommandRequest>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Sequence,
    Auto,
    Redstone,
}

fn mode(state: BlockState) -> Mode {
    match state.block().name() {
        REPEATING => Mode::Auto,
        CHAIN => Mode::Sequence,
        _ => Mode::Redstone,
    }
}

pub fn is_command_block(state: BlockState) -> bool {
    matches!(state.block().name(), COMMAND_BLOCK | REPEATING | CHAIN)
}

impl Level {
    fn command_block(&self, pos: Pos) -> Option<&CommandBlock> {
        match &self.block_entity(pos)?.data {
            Data::CommandBlock(command) => Some(command),
            _ => None,
        }
    }

    fn command_block_mut(&mut self, pos: Pos) -> Option<&mut CommandBlock> {
        match &mut self.block_entity_mut(pos)?.data {
            Data::CommandBlock(command) => Some(command),
            _ => None,
        }
    }

    pub(in crate::world) fn command_block_signal(&self, pos: Pos) -> i32 {
        self.command_block(pos)
            .map_or(0, |command| command.base.success_count)
    }

    pub(in crate::world) fn command_block_placed(
        &mut self,
        pos: Pos,
        state: BlockState,
        has_data: bool,
        feedback: bool,
    ) {
        if self.command_block(pos).is_none() {
            return;
        }
        if !has_data {
            if let Some(command) = self.command_block_mut(pos) {
                command.base.track_output = feedback;
            }
            self.set_command_automatic(pos, state, state.block().name() == CHAIN);
        }
        let powered = self.has_neighbor_signal(pos);
        self.set_command_powered(pos, state, powered);
    }

    pub(in crate::world) fn command_block_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        if self.command_block(pos).is_some() {
            let powered = self.has_neighbor_signal(pos);
            self.set_command_powered(pos, state, powered);
        }
    }

    pub(in crate::world) fn command_block_loaded(&mut self, pos: Pos) {
        let state = self.block(pos);
        let Some(command) = self
            .command_block_mut(pos)
            .filter(|command| command.switched_on)
        else {
            return;
        };
        command.switched_on = false;
        if !command.powered && mode(state) != Mode::Sequence {
            self.mark_condition_met(pos);
            self.schedule_tick(pos, state.block(), DELAY);
        }
    }

    fn set_command_automatic(&mut self, pos: Pos, state: BlockState, auto: bool) {
        let Some(command) = self.command_block_mut(pos) else {
            return;
        };
        let was = command.auto;
        command.auto = auto;
        if !was && auto && !command.powered && mode(state) != Mode::Sequence {
            self.mark_condition_met(pos);
            self.schedule_tick(pos, state.block(), DELAY);
        }
    }

    fn set_command_powered(&mut self, pos: Pos, state: BlockState, powered: bool) {
        let Some(command) = self.command_block_mut(pos) else {
            return;
        };
        if command.powered == powered {
            return;
        }
        command.powered = powered;
        if powered && !command.auto && mode(state) != Mode::Sequence {
            self.mark_condition_met(pos);
            self.schedule_tick(pos, state.block(), DELAY);
        }
    }

    fn mark_condition_met(&mut self, pos: Pos) -> bool {
        let state = self.block(pos);
        let met = if is_command_block(state) && is_true(state, CONDITIONAL) {
            let behind = facing(state).map(|direction| direction.opposite().relative(pos));
            behind
                .filter(|behind| is_command_block(self.block(*behind)))
                .and_then(|behind| self.command_block(behind))
                .is_some_and(|command| command.base.success_count > 0)
        } else {
            true
        };
        if let Some(command) = self.command_block_mut(pos) {
            command.condition_met = met;
        }
        met
    }

    fn clear_success(&mut self, pos: Pos) {
        if let Some(command) = self.command_block_mut(pos) {
            command.base.success_count = 0;
        }
    }
}
