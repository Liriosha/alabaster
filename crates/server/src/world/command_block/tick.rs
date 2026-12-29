use calcite_data::{Block, BlockState, Direction};
use calcite_nbt::Tag;

use super::super::Level;
use super::super::block_entities::Perform;
use super::super::blocks::{Pos, named};
use super::super::interaction::{facing, is_true};
use super::{CHAIN, CONDITIONAL, DELAY, Mode, mode};
use crate::game::component::Component;
use crate::log;

pub struct CommandRequest {
    pub pos: Pos,
    pub command: String,
    pub name: Option<Component>,
    pub track_output: bool,
    pub facing: Direction,
}

pub struct CommandOutcome {
    pub successes: i32,
    pub output: Option<Tag>,
}

pub(super) struct TickRun {
    pos: Pos,
    block: Block,
    repeating: bool,
    performing: (Pos, Option<u64>),
    chain: Option<Chain>,
}

struct Chain {
    pos: Pos,
    direction: Direction,
    remaining: Option<i32>,
    resuming: Option<BlockState>,
}

enum Step {
    Finished(bool),
    Started(Box<CommandRequest>),
}

impl Level {
    pub(in crate::world) fn command_block_tick(&mut self, state: BlockState, pos: Pos) {
        let Some(command) = self.command_block(pos) else {
            return;
        };
        let (command_set, was_met) = (!command.base.command.is_empty(), command.condition_met);
        let current = mode(state);
        let mut run = TickRun {
            pos,
            block: state.block(),
            repeating: current == Mode::Auto,
            performing: (pos, None),
            chain: None,
        };
        if current != Mode::Sequence {
            if run.repeating {
                self.mark_condition_met(pos);
            }
            if was_met {
                run.chain = facing(state).map(|direction| Chain {
                    pos,
                    direction,
                    remaining: None,
                    resuming: None,
                });
                if !command_set {
                    self.clear_success(pos);
                } else if let Step::Started(request) = self.begin_perform(pos) {
                    self.pause_command_tick(run, *request);
                    return;
                }
            } else if is_true(state, CONDITIONAL) {
                self.clear_success(pos);
            }
        }
        self.continue_command_tick(run);
    }

    pub fn take_command_request(&mut self) -> Option<CommandRequest> {
        self.command_blocks.request.take()
    }

    pub(in crate::world) fn command_tick_paused(&self) -> bool {
        self.command_blocks.running.is_some()
    }

    pub(in crate::world) fn command_finished(&mut self, outcome: CommandOutcome) {
        let Some(run) = self.command_blocks.running.take() else {
            return;
        };
        self.finish_perform(run.performing, outcome);
        self.continue_command_tick(run);
    }

    fn pause_command_tick(&mut self, mut run: TickRun, request: CommandRequest) {
        run.performing = (
            request.pos,
            self.block_entity(request.pos).map(|entity| entity.serial),
        );
        self.command_blocks.running = Some(run);
        self.command_blocks.request = Some(request);
    }

    fn continue_command_tick(&mut self, mut run: TickRun) {
        if let Some(chain) = run.chain.as_mut()
            && let Some(request) = self.continue_chain(chain)
        {
            self.pause_command_tick(run, request);
            return;
        }
        if run.repeating
            && self
                .command_block(run.pos)
                .is_some_and(|command| command.powered || command.auto)
        {
            self.schedule_tick(run.pos, run.block, DELAY);
        }
        self.update_neighbour_for_output_signal(run.pos, run.block);
    }

    fn continue_chain(&mut self, chain: &mut Chain) -> Option<CommandRequest> {
        if let Some(state) = chain.resuming.take() {
            self.update_neighbour_for_output_signal(chain.pos, state.block());
            chain.direction = facing(state).unwrap_or(chain.direction);
        }
        let limit = self.command_blocks.rules.max_sequence;
        let remaining = chain.remaining.get_or_insert(limit);
        let chain_block = named(CHAIN);
        while *remaining > 0 {
            *remaining -= 1;
            chain.pos = chain.direction.relative(chain.pos);
            let state = self.block(chain.pos);
            let Some(command) = self
                .command_block(chain.pos)
                .filter(|_| state.block() == chain_block)
            else {
                break;
            };
            if command.powered || command.auto {
                if self.mark_condition_met(chain.pos) {
                    match self.begin_perform(chain.pos) {
                        Step::Finished(false) => break,
                        Step::Finished(true) => {
                            self.update_neighbour_for_output_signal(chain.pos, state.block())
                        }
                        Step::Started(request) => {
                            chain.resuming = Some(state);
                            return Some(*request);
                        }
                    }
                } else if is_true(state, CONDITIONAL) {
                    self.clear_success(chain.pos);
                }
            }
            chain.direction = facing(state).unwrap_or(chain.direction);
        }
        if *remaining <= 0 {
            log::warn(&format!(
                "Command Block chain tried to execute more than {} steps!",
                self.command_blocks.rules.max_sequence.max(0)
            ));
        }
        None
    }

    fn begin_perform(&mut self, pos: Pos) -> Step {
        let game_time = self.game_time();
        let enabled = self.command_blocks.rules.enabled;
        let direction = facing(self.block(pos)).unwrap_or(Direction::North);
        let Some(command) = self.command_block_mut(pos) else {
            return Step::Finished(false);
        };
        let base = &mut command.base;
        match base.start_perform(game_time, enabled) {
            Perform::Finished(performed) => Step::Finished(performed),
            Perform::Run => Step::Started(Box::new(CommandRequest {
                pos,
                command: base.command.clone(),
                name: base.custom_name.as_deref().cloned(),
                track_output: base.track_output,
                facing: direction,
            })),
        }
    }

    fn finish_perform(&mut self, (pos, serial): (Pos, Option<u64>), outcome: CommandOutcome) {
        let game_time = self.game_time();
        let replaced = self.block_entity(pos).map(|entity| entity.serial) != serial;
        let updated = if replaced {
            outcome.output.is_some()
        } else {
            self.command_block_mut(pos).is_some_and(|command| {
                command
                    .base
                    .finish_perform(outcome.successes, outcome.output, game_time)
            })
        };
        if updated {
            self.send_block_updated(pos);
        }
    }
}
