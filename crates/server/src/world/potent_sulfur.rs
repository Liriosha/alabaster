use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};
use calcite_physics::CollisionContext;
use calcite_random::{PositionalRandomFactory, RandomSource, XoroshiroRandom};

use super::Level;
use super::block_entities::{Data, NO_COUNTDOWN};
use super::blocks::{Pos, UPDATE_ALL, named, sound_event};
use super::game_events::Context;
use super::interaction::{Effect, value, with};

const STATE: &str = "potent_sulfur_state";
const POTENT_SULFUR: &str = "minecraft:potent_sulfur";
const GEYSER_SALT: i64 = -904_011_478;
const MAX_WATER_ABOVE: i32 = 4;
const GAS_PERIOD: i64 = 10;
const COUNTDOWN_PERIOD: i64 = 20;
const GEYSER_HEIGHT_PER_WATER: i32 = 6;
const ERUPTION_START: &str = "minecraft:block.potent_sulfur.geyser_eruption";
const CONTINUOUS_START: &str = "minecraft:block.potent_sulfur.geyser_continuous_eruption";
const BLOCK_ACTIVATE: &str = "minecraft:block_activate";
const BLOCK_DEACTIVATE: &str = "minecraft:block_deactivate";
const WATER: &str = "minecraft:water";

static SULFUR: LazyLock<Block> = LazyLock::new(|| named(POTENT_SULFUR));
static WATER_BLOCK: LazyLock<Block> = LazyLock::new(|| named(WATER));

pub struct GeyserLaunch {
    pub min: Pos,
    pub height: i32,
    pub water_blocks: i32,
}

pub enum Geyser {
    Gas(Pos),
    Launch(GeyserLaunch),
}

pub fn is_potent_sulfur(block: Block) -> bool {
    block == *SULFUR
}

impl Level {
    pub(in crate::world) fn tick_potent_sulfur(&mut self, pos: Pos) {
        let state = self.block(pos);
        match value(state, STATE).unwrap_or_default() {
            "wet" => self.noxious_gas(pos),
            "dormant" => {
                self.geyser_countdown(state, pos);
                self.noxious_gas(pos);
            }
            "erupting" => {
                self.launch_from_geyser(pos);
                self.geyser_countdown(state, pos);
            }
            "continuous" => self.launch_from_geyser(pos),
            _ => {}
        }
    }

    pub(in crate::world) fn potent_sulfur_placed(&mut self, state: BlockState, pos: Pos) {
        let continuous = match value(state, STATE) {
            Some("continuous") => true,
            Some("erupting") => false,
            _ => return,
        };
        self.block_event(pos, state.block(), 0, 0);
        self.play_sound(
            sound_event(if continuous {
                CONTINUOUS_START
            } else {
                ERUPTION_START
            }),
            pos,
            1.0,
            1.0,
        );
        self.block_game_event(BLOCK_ACTIVATE, pos, Context::of(None, Some(state)));
    }

    pub fn reset_potent_sulfur(&mut self, pos: Pos) {
        if let Some(entity) = self.block_entity_mut(pos)
            && let Data::PotentSulfur(countdown) = &mut entity.data
        {
            *countdown = NO_COUNTDOWN;
        }
    }

    fn noxious_gas(&mut self, pos: Pos) {
        if self.game_time() % GAS_PERIOD != 0 {
            return;
        }
        if let Some(source) = self.gas_source(pos) {
            self.queue_effect(Effect::Geyser(Geyser::Gas(source)));
        }
    }

    fn launch_from_geyser(&mut self, pos: Pos) {
        let Some(source) = self.gas_source(pos) else {
            return;
        };
        let water_blocks = source[1] - pos[1] - 1;
        let above = Direction::Up.relative(pos);
        let height = self.unobstructed_height(above, water_blocks);
        self.queue_effect(Effect::Geyser(Geyser::Launch(GeyserLaunch {
            min: above,
            height,
            water_blocks,
        })));
    }

    fn geyser_countdown(&mut self, state: BlockState, pos: Pos) {
        if self.game_time() % COUNTDOWN_PERIOD != 0 {
            return;
        }
        let Some(source) = self.gas_source(pos) else {
            return;
        };
        let dormant = value(state, STATE) == Some("dormant");
        let mut countdown = match self.block_entity(pos).map(|entity| &entity.data) {
            Some(Data::PotentSulfur(countdown)) => *countdown,
            _ => return,
        };
        if countdown <= 0 {
            let water_blocks = source[1] - pos[1] - 1;
            let mut random = self.geyser_random(pos);
            countdown = if dormant {
                10 * (water_blocks - 1) + random.next_int_between_inclusive(15, 30)
            } else {
                random.next_int();
                water_blocks - 1 + random.next_int_between_inclusive(1, 2)
            };
        }
        if countdown > 0 {
            countdown -= 1;
        }
        if let Some(entity) = self.block_entity_mut(pos)
            && let Data::PotentSulfur(stored) = &mut entity.data
        {
            *stored = countdown;
        }
        if countdown == 0 {
            let next = if dormant { "erupting" } else { "dormant" };
            self.set_block(pos, with(state, STATE, next), UPDATE_ALL);
            if !dormant {
                self.block_game_event(BLOCK_DEACTIVATE, pos, Context::of(None, Some(state)));
            }
        }
    }

    fn geyser_random(&self, pos: Pos) -> XoroshiroRandom {
        let [x, y, z] = pos;
        XoroshiroRandom::new(self.world_seed ^ GEYSER_SALT)
            .fork_positional()
            .at(x, y, z)
    }

    pub fn gas_source(&self, origin: Pos) -> Option<Pos> {
        let context = CollisionContext::Position {
            y: f64::from(origin[1]),
        };
        let mut pos = Direction::Up.relative(origin);
        while pos[1] <= origin[1] + MAX_WATER_ABOVE + 1 {
            let state = self.block(pos);
            let water_source = state.fluid().is_water_source();
            if !water_source
                || state.block() != *WATER_BLOCK && !self.geyser_passable(state, pos, &context)
            {
                return (state.is_air() || self.geyser_passable(state, pos, &context))
                    .then_some(pos);
            }
            pos = Direction::Up.relative(pos);
        }
        None
    }

    fn unobstructed_height(&self, pos: Pos, water_blocks: i32) -> i32 {
        let height = GEYSER_HEIGHT_PER_WATER * water_blocks;
        let context = CollisionContext::Position {
            y: f64::from(pos[1] - 1),
        };
        (0..height)
            .find(|offset| {
                let at = [pos[0], pos[1] + offset, pos[2]];
                !self.geyser_passable(self.block(at), at, &context)
            })
            .unwrap_or(height)
    }

    pub fn geyser_passable(&self, state: BlockState, pos: Pos, context: &CollisionContext) -> bool {
        state.is_air()
            || state.block() == *WATER_BLOCK
            || context.collision_shape(state, self, pos).is_empty()
    }
}
