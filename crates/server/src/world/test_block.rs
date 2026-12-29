use std::sync::LazyLock;

use calcite_data::{Block, BlockState};

use super::Level;
use super::block_entities::{Data, TestBlock};
use super::blocks::{Pos, UPDATE_CLIENTS, named};
use super::interaction::{value, with};
use crate::log;

const START: &str = "start";
const LOG: &str = "log";
const MAX_SIGNAL: i32 = 15;
const MODE: &str = "mode";

static TEST_BLOCK: LazyLock<Block> = LazyLock::new(|| named("minecraft:test_block"));

fn block_pos([x, y, z]: Pos) -> String {
    format!("BlockPos{{x={x}, y={y}, z={z}}}")
}

impl Level {
    fn test_block_mut(&mut self, pos: Pos) -> Option<&mut TestBlock> {
        match &mut self.block_entity_mut(pos)?.data {
            Data::TestBlock(test) => Some(test),
            _ => None,
        }
    }

    pub fn edit_test_block(&mut self, pos: Pos, mode: &'static str, message: String) -> bool {
        let Some(test) = self.test_block_mut(pos) else {
            return false;
        };
        test.mode = mode;
        let state = self.block(pos);
        if state.block() == *TEST_BLOCK {
            self.set_block(pos, with(state, MODE, mode), UPDATE_CLIENTS);
        }
        if let Some(test) = self.test_block_mut(pos) {
            test.message = message;
        }
        self.block_entity_changed(pos);
        self.send_block_updated(pos);
        true
    }

    pub fn test_block(&self, pos: Pos) -> Option<&TestBlock> {
        match &self.block_entity(pos)?.data {
            Data::TestBlock(test) => Some(test),
            _ => None,
        }
    }

    pub(in crate::world) fn test_block_signal(&self, state: BlockState, pos: Pos) -> i32 {
        if value(state, MODE) != Some(START) {
            return 0;
        }
        if self.test_block(pos).is_some_and(|test| test.powered) {
            MAX_SIGNAL
        } else {
            0
        }
    }

    pub(in crate::world) fn test_block_neighbor_changed(&mut self, pos: Pos) {
        let signal = self.has_neighbor_signal(pos);
        let Some(test) = self.test_block_mut(pos).filter(|test| test.mode != START) else {
            return;
        };
        if signal && !test.powered {
            test.powered = true;
            self.trigger_test_block(pos);
        } else if !signal && test.powered {
            test.powered = false;
        }
    }

    pub(in crate::world) fn test_block_tick(&mut self, pos: Pos) {
        self.reset_test_block(pos);
    }

    pub fn trigger_test_block(&mut self, pos: Pos) {
        let block = self.block(pos).block();
        let Some(test) = self.test_block_mut(pos) else {
            return;
        };
        if test.mode == START {
            test.powered = true;
            let (mode, message) = (test.mode, test.message.clone());
            self.update_neighbors_at(pos, block);
            log_test(pos, mode, &message);
            return;
        }
        if test.mode == LOG {
            log_test(pos, test.mode, &test.message);
        }
        test.triggered = true;
    }

    pub fn reset_test_block(&mut self, pos: Pos) {
        let block = self.block(pos).block();
        let Some(test) = self.test_block_mut(pos) else {
            return;
        };
        test.triggered = false;
        if test.mode == START {
            test.powered = false;
            self.update_neighbors_at(pos, block);
        }
    }
}

fn log_test(pos: Pos, mode: &str, message: &str) {
    if !message.trim().is_empty() {
        log::info(&format!("Test {mode} (at {}): {message}", block_pos(pos)));
    }
}
