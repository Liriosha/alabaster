use calcite_data::BlockState;
use calcite_java::mth;
use calcite_random::RandomSource;

use super::Arena;
use crate::game::entities::tick::Effect;
use crate::physics::Aabb;
use crate::world::dragon_blocks::{DragonWall, dragon_wall};

const DESTROY_EVENT: i32 = 2008;
const UPDATE_ALL: u32 = 3;

#[derive(Default)]
pub struct Walls {
    removed: Vec<([i32; 3], BlockState)>,
}

impl Walls {
    fn state(&self, arena: &Arena, pos: [i32; 3]) -> BlockState {
        self.removed
            .iter()
            .rev()
            .find(|(at, _)| *at == pos)
            .map_or_else(|| arena.level.block(pos), |(_, state)| *state)
    }

    pub fn check(
        &mut self,
        arena: &Arena,
        area: Aabb,
        random: &mut impl RandomSource,
        effects: &mut Vec<Effect>,
    ) -> bool {
        let low = area.min.map(mth::floor);
        let high = area.max.map(mth::floor);
        let mut hit_wall = false;
        let mut destroyed = false;
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    let pos = [x, y, z];
                    let state = self.state(arena, pos);
                    match dragon_wall(state, arena.griefing) {
                        DragonWall::Through => {}
                        DragonWall::Blocks => hit_wall = true,
                        DragonWall::Breaks => {
                            destroyed = self.remove(arena, pos, state, effects) || destroyed
                        }
                    }
                }
            }
        }
        if destroyed {
            let pos = std::array::from_fn(|axis| {
                low[axis] + random.next_int_bounded(high[axis] - low[axis] + 1)
            });
            effects.push(Effect::LevelEvent(DESTROY_EVENT, pos, 0));
        }
        hit_wall
    }

    fn remove(
        &mut self,
        arena: &Arena,
        pos: [i32; 3],
        state: BlockState,
        effects: &mut Vec<Effect>,
    ) -> bool {
        let left = state.fluid_block();
        if left == state || !arena.level.is_in_valid_bounds(pos) {
            return false;
        }
        self.removed.push((pos, left));
        effects.push(Effect::SetBlock(pos, left, UPDATE_ALL));
        true
    }
}
