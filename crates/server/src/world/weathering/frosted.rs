use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};
use calcite_lighting::LightLayer;
use calcite_random::RandomSource;

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_CLIENTS, named};
use super::super::interaction::{value, with};

const AGE: &str = "age";
const MAX_AGE: i32 = 3;
const NEIGHBORS_TO_AGE: usize = 4;
const NEIGHBORS_TO_MELT: usize = 2;
const MELT_LIGHT: i32 = 11;
const MELT_ODDS: i32 = 3;
const PLACE_DELAY: (i32, i32) = (60, 120);
const AGE_DELAY: (i32, i32) = (20, 40);
const THE_END: &str = "minecraft:the_end";

static FROSTED_ICE: LazyLock<Block> = LazyLock::new(|| named("minecraft:frosted_ice"));

pub fn is_frosted_ice(block: Block) -> bool {
    block == *FROSTED_ICE
}

fn age(state: BlockState) -> i32 {
    value(state, AGE)
        .and_then(|age| age.parse().ok())
        .unwrap_or(0)
}

fn between(random: &mut impl RandomSource, (min, max): (i32, i32)) -> i32 {
    if min >= max {
        min
    } else {
        random.next_int_bounded(max - min + 1) + min
    }
}

impl Level {
    pub(in crate::world) fn frosted_ice_placed(&mut self, pos: Pos) {
        let delay = between(&mut self.random, PLACE_DELAY);
        self.schedule_tick(pos, *FROSTED_ICE, delay);
    }

    pub(in crate::world) fn frosted_ice_neighbor_changed(
        &mut self,
        state: BlockState,
        pos: Pos,
        source: Block,
    ) {
        if source == *FROSTED_ICE && self.fewer_frosted_neighbours(pos, NEIGHBORS_TO_MELT) {
            self.melt_ice(state, pos);
        }
    }

    pub(in crate::world) fn frosted_ice_tick(&mut self, state: BlockState, pos: Pos) {
        if self.random.next_int_bounded(MELT_ODDS) == 0
            || self.fewer_frosted_neighbours(pos, NEIGHBORS_TO_AGE)
        {
            let brightness = if self.name == THE_END {
                self.brightness(LightLayer::Block, pos)
            } else {
                self.raw_brightness(pos, self.sky_darken)
            };
            if brightness > MELT_LIGHT - age(state) - i32::from(state.light().dampening())
                && self.slightly_melt(state, pos)
            {
                for direction in Direction::ALL {
                    let neighbour_pos = direction.relative(pos);
                    let neighbour = self.block(neighbour_pos);
                    if neighbour.block() == *FROSTED_ICE
                        && !self.slightly_melt(neighbour, neighbour_pos)
                    {
                        let delay = between(&mut self.random, AGE_DELAY);
                        self.schedule_tick(neighbour_pos, *FROSTED_ICE, delay);
                    }
                }
                return;
            }
        }
        let delay = between(&mut self.random, AGE_DELAY);
        self.schedule_tick(pos, *FROSTED_ICE, delay);
    }

    fn slightly_melt(&mut self, state: BlockState, pos: Pos) -> bool {
        let age = age(state);
        if age < MAX_AGE {
            self.set_block(
                pos,
                with(state, AGE, &(age + 1).to_string()),
                UPDATE_CLIENTS,
            );
            return false;
        }
        self.melt_ice(state, pos);
        true
    }

    fn fewer_frosted_neighbours(&self, pos: Pos, limit: usize) -> bool {
        Direction::ALL
            .iter()
            .filter(|direction| self.block(direction.relative(pos)).block() == *FROSTED_ICE)
            .take(limit)
            .count()
            < limit
    }
}
