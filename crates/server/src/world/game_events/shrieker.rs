use std::sync::LazyLock;

use calcite_data::{Block, BlockState};

use super::super::Level;
use super::super::block_entities::Data;
use super::super::blocks::{Pos, UPDATE_ALL, UPDATE_CLIENTS, named};
use super::super::interaction::{Effect, is_true, with_bool};
use super::{Context, Source};

const SHRIEKING: &str = "shrieking";
const SHRIEKING_TICKS: i32 = 90;
const SHRIEK_EVENT: i32 = 3007;
const SHRIEK: &str = "minecraft:shriek";

static SHRIEKER: LazyLock<Block> = LazyLock::new(|| named("minecraft:sculk_shrieker"));

pub fn is_shrieker(block: Block) -> bool {
    block == *SHRIEKER
}

impl Level {
    pub(super) fn shrieker_can_receive(&self, pos: Pos, context: &Context) -> bool {
        !is_true(self.block(pos), SHRIEKING)
            && context.source.is_some_and(|source| source.player.is_some())
    }

    pub(super) fn shrieker_received(&mut self, pos: Pos, source: Option<Source>) {
        if let Some(player) = source.and_then(|source| source.player) {
            self.queue_effect(Effect::Shriek(pos, player));
        }
    }

    pub fn reset_shrieker_warning(&mut self, pos: Pos) {
        if let Some(Data::SculkShrieker(shrieker)) =
            self.block_entity_mut(pos).map(|entity| &mut entity.data)
        {
            shrieker.warning_level = 0;
        }
    }

    pub fn set_shrieker_warning(&mut self, pos: Pos, warning: i32) {
        if let Some(Data::SculkShrieker(shrieker)) =
            self.block_entity_mut(pos).map(|entity| &mut entity.data)
        {
            shrieker.warning_level = warning;
        }
    }

    pub fn shrieker_warning(&self, pos: Pos) -> i32 {
        match self.block_entity(pos).map(|entity| &entity.data) {
            Some(Data::SculkShrieker(shrieker)) => shrieker.warning_level,
            _ => 0,
        }
    }

    pub fn shriek(&mut self, pos: Pos, state: BlockState, source: Option<Source>) {
        self.set_block(pos, with_bool(state, SHRIEKING, true), UPDATE_CLIENTS);
        self.schedule_tick(pos, state.block(), SHRIEKING_TICKS);
        self.level_event(SHRIEK_EVENT, pos, 0);
        self.block_game_event(SHRIEK, pos, Context::of(source, None));
    }

    pub(in crate::world) fn sculk_shrieker_tick(&mut self, state: BlockState, pos: Pos) {
        if is_true(state, SHRIEKING) {
            let quiet = with_bool(state, SHRIEKING, false);
            self.set_block(pos, quiet, UPDATE_ALL);
            if self
                .block_entity(pos)
                .is_some_and(|entity| matches!(entity.data, Data::SculkShrieker(_)))
            {
                let warning = self.shrieker_warning(pos);
                self.queue_effect(Effect::Respond(pos, quiet, warning));
            }
        }
    }

    pub(in crate::world) fn shrieker_pre_remove(&mut self, pos: Pos, old: BlockState) {
        if is_true(old, SHRIEKING) {
            let warning = self.shrieker_warning(pos);
            self.queue_effect(Effect::Respond(pos, old, warning));
        }
    }
}
