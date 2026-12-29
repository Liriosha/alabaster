use std::sync::LazyLock;

use super::game_events::{BLOCK_CHANGE, Context, Source};
use calcite_data::{BlockState, Direction};

use super::Level;
use super::block_entities::{Bell, Data, type_id};
use super::blocks::{Pos, UPDATE_ALL, sound_event};
use super::interaction::Effect;
use super::interaction::{facing, is_true, value, with_bool};

const ATTACHMENT: &str = "attachment";
const POWERED: &str = "powered";
const FLOOR: &str = "floor";
const CEILING: &str = "ceiling";
const SINGLE_WALL: &str = "single_wall";
const DOUBLE_WALL: &str = "double_wall";
const RING_EVENT: u8 = 1;
const RING_VOLUME: f32 = 2.0;
const RING_PITCH: f32 = 1.0;
const HIT_TOP: f32 = 0.8124;

const SHAKE_TICKS: i32 = 50;
const TICKS_BEFORE_RESONATION: i32 = 5;
const RESONATION_TICKS: i32 = 40;

static RESONATE_SOUND: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.bell.resonate"));
static BELL_SOUND: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:block.bell.use"));
static BELL_ENTITY: LazyLock<Option<u16>> = LazyLock::new(|| type_id("minecraft:bell"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BellCall {
    Rang(Pos),
    Listen(Pos),
    Glow(Pos),
}

fn proper_hit(state: BlockState, face: Direction, height: f64) -> bool {
    if !face.is_horizontal() || height > f64::from(HIT_TOP) {
        return false;
    }
    let Some(facing) = facing(state) else {
        return false;
    };
    match value(state, ATTACHMENT) {
        Some(FLOOR) => facing.axis() == face.axis(),
        Some(SINGLE_WALL | DOUBLE_WALL) => facing.axis() != face.axis(),
        Some(CEILING) => true,
        _ => false,
    }
}

impl Level {
    pub(in crate::world) fn bell_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        let signal = self.has_neighbor_signal(pos);
        if signal == is_true(state, POWERED) {
            return;
        }
        if signal {
            self.ring_bell(pos, None, None);
        }
        self.set_block(pos, with_bool(state, POWERED, signal), UPDATE_ALL);
    }

    pub fn ring_bell(
        &mut self,
        pos: Pos,
        direction: Option<Direction>,
        source: Option<Source>,
    ) -> bool {
        let state = self.block(pos);
        if !self.has_bell_entity(pos) {
            return false;
        }
        let Some(direction) = direction.or_else(|| facing(state)) else {
            return false;
        };
        if let Some(bell) = self.bell_mut(pos) {
            if bell.shaking {
                bell.ticks = 0;
            } else {
                bell.shaking = true;
            }
        }
        self.block_event(pos, state.block(), RING_EVENT, direction as u8);
        self.play_sound(*BELL_SOUND, pos, RING_VOLUME, RING_PITCH);
        self.block_game_event(BLOCK_CHANGE, pos, Context::of(source, None));
        true
    }

    pub fn hit_bell(
        &mut self,
        state: BlockState,
        pos: Pos,
        face: Direction,
        height: f64,
        source: Option<Source>,
    ) -> Option<bool> {
        proper_hit(state, face, height).then(|| self.ring_bell(pos, Some(face), source))
    }

    pub(in crate::world) fn bell_triggered(&mut self, pos: Pos, b0: u8) -> bool {
        if b0 != RING_EVENT {
            return false;
        }
        let Some(bell) = self.bell_mut(pos) else {
            return false;
        };
        bell.resonation_ticks = 0;
        bell.ticks = 0;
        bell.shaking = true;
        self.queue_effect(Effect::Bell(BellCall::Rang(pos)));
        true
    }

    pub fn bell_mut(&mut self, pos: Pos) -> Option<&mut Bell> {
        match &mut self.block_entity_mut(pos)?.data {
            Data::Bell(bell) => Some(bell),
            _ => None,
        }
    }

    pub(in crate::world) fn tick_bell(&mut self, pos: Pos) {
        let Some(bell) = self.bell_mut(pos) else {
            return;
        };
        if bell.shaking {
            bell.ticks += 1;
        }
        if bell.ticks >= SHAKE_TICKS {
            bell.shaking = false;
            bell.ticks = 0;
        }
        if bell.ticks >= TICKS_BEFORE_RESONATION && bell.resonation_ticks == 0 {
            self.queue_effect(Effect::Bell(BellCall::Listen(pos)));
            return;
        }
        self.step_resonation(pos);
    }

    pub fn resonate_bell(&mut self, pos: Pos) {
        let Some(bell) = self.bell_mut(pos) else {
            return;
        };
        bell.resonating = true;
        self.play_sound(*RESONATE_SOUND, pos, 1.0, 1.0);
        self.step_resonation(pos);
    }

    fn step_resonation(&mut self, pos: Pos) {
        let Some(bell) = self.bell_mut(pos).filter(|bell| bell.resonating) else {
            return;
        };
        if bell.resonation_ticks < RESONATION_TICKS {
            bell.resonation_ticks += 1;
            return;
        }
        bell.resonating = false;
        self.queue_effect(Effect::Bell(BellCall::Glow(pos)));
    }

    fn has_bell_entity(&self, pos: Pos) -> bool {
        self.block_entity(pos)
            .is_some_and(|entity| Some(entity.kind) == *BELL_ENTITY)
    }
}
