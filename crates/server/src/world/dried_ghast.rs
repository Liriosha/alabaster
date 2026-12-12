use std::sync::LazyLock;

use calcite_data::BlockState;

use super::Level;
use super::blocks::{Pos, UPDATE_CLIENTS, sound_event};
use super::game_events::{BLOCK_CHANGE, Context};
use super::hatching::Hatchling;
use super::interaction::{value, with};

const HYDRATION: &str = "hydration";
const WATERLOGGED: &str = "waterlogged";
const FACING: &str = "facing";
const MAX_HYDRATION: i32 = 3;
const HYDRATION_DELAY: i32 = 5000;
const HAPPY_GHAST: &str = "minecraft:happy_ghast";
const VOLUME: f32 = 1.0;
const PITCH: f32 = 1.0;
const QUARTER_TURN: f32 = 90.0;
const HORIZONTAL_TURNS: [&str; 4] = ["south", "west", "north", "east"];
const BOTTOM_CENTER: f64 = 0.5;
static TRANSITION: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.dried_ghast.transition"));
static GHASTLING_SPAWN: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:entity.ghastling.spawn"));

fn hydration(state: BlockState) -> i32 {
    value(state, HYDRATION)
        .and_then(|text| text.parse().ok())
        .unwrap_or(0)
}

fn waterlogged(state: BlockState) -> bool {
    value(state, WATERLOGGED) == Some("true")
}

fn facing_yaw(state: BlockState) -> f32 {
    let turns = HORIZONTAL_TURNS
        .iter()
        .position(|name| value(state, FACING) == Some(name))
        .unwrap_or(0);
    turns as f32 * QUARTER_TURN
}

impl Level {
    pub(in crate::world) fn dried_ghast_random_tick(&mut self, state: BlockState, pos: Pos) {
        if (waterlogged(state) || hydration(state) > 0)
            && !self.has_scheduled_tick(pos, state.block())
        {
            self.schedule_tick(pos, state.block(), HYDRATION_DELAY);
        }
    }

    pub(in crate::world) fn dried_ghast_tick(&mut self, state: BlockState, pos: Pos) {
        let level = hydration(state);
        if !waterlogged(state) {
            if level > 0 {
                self.set_block(
                    pos,
                    with(state, HYDRATION, &(level - 1).to_string()),
                    UPDATE_CLIENTS,
                );
                self.block_game_event(BLOCK_CHANGE, pos, Context::of(None, Some(state)));
            }
            return;
        }
        if level < MAX_HYDRATION {
            self.play_sound(*TRANSITION, pos, VOLUME, PITCH);
            self.set_block(
                pos,
                with(state, HYDRATION, &(level + 1).to_string()),
                UPDATE_CLIENTS,
            );
            self.block_game_event(BLOCK_CHANGE, pos, Context::of(None, Some(state)));
            return;
        }
        self.remove_block(pos);
        let [x, y, z] = pos;
        let position = [
            f64::from(x) + BOTTOM_CENTER,
            f64::from(y),
            f64::from(z) + BOTTOM_CENTER,
        ];
        self.hatch(Hatchling {
            kind: HAPPY_GHAST,
            position,
            y_rot: facing_yaw(state),
            baby: true,
            home: None,
            persistent: false,
            turns_head: true,
            sound: Some(*GHASTLING_SPAWN),
        });
    }
}
