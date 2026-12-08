use calcite_data::BlockState;
use calcite_random::RandomSource;

use super::super::Level;
use super::super::block_entities::Data;
use super::super::blocks::{Pos, UPDATE_ALL};
use super::super::interaction::value;

const DAILY_CHANCE: f32 = 0.056_888_89;
const SCAN_DISTANCE: i32 = 4;
const UNAFFECTED_MODIFIER: f32 = 0.75;
const HALF: &str = "half";
const UPPER: &str = "upper";
const CHEST_TYPE: &str = "type";
const RIGHT: &str = "right";

impl Level {
    pub(in crate::world) fn weathering_random_tick(&mut self, state: BlockState, pos: Pos) {
        if value(state, HALF) == Some(UPPER) {
            return;
        }
        if self.random.next_float() >= DAILY_CHANCE {
            return;
        }
        if let Some(weathered) = self.next_weathering(state, pos) {
            self.set_block(pos, weathered, UPDATE_ALL);
        }
    }

    pub(in crate::world) fn weathering_chest_random_tick(&mut self, state: BlockState, pos: Pos) {
        let is_chest = self
            .block_entity(pos)
            .is_some_and(|entity| matches!(entity.data, Data::Container(_)));
        if value(state, CHEST_TYPE) != Some(RIGHT) && is_chest && !self.has_container_users(pos) {
            self.weathering_random_tick(state, pos);
        }
    }

    fn next_weathering(&mut self, state: BlockState, [x, y, z]: Pos) -> Option<BlockState> {
        let age = state.block().weathering_age()?;
        let (mut older, mut same) = (0, 0);
        for dx in -SCAN_DISTANCE..=SCAN_DISTANCE {
            let rest = SCAN_DISTANCE - dx.abs();
            for dy in -rest..=rest {
                let reach = rest - dy.abs();
                for dz in -reach..=reach {
                    if dx == 0 && dy == 0 && dz == 0 {
                        continue;
                    }
                    let Some(found) = self
                        .block([x + dx, y + dy, z + dz])
                        .block()
                        .weathering_age()
                    else {
                        continue;
                    };
                    if found < age {
                        return None;
                    }
                    if found > age {
                        older += 1;
                    } else {
                        same += 1;
                    }
                }
            }
        }
        let chance = (older + 1) as f32 / (older + same + 1) as f32;
        let modifier = if age == 0 { UNAFFECTED_MODIFIER } else { 1.0 };
        let actual = chance * chance * modifier;
        if self.random.next_float() < actual {
            state
                .block()
                .weathers_into()
                .map(|next| next.default_state().with_properties_of(state))
        } else {
            None
        }
    }
}
