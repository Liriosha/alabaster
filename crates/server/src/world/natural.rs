use calcite_data::{BlockState, RandomTickRule, ShapeRule};

use super::Level;
use super::blocks::Pos;

impl Level {
    pub(in crate::world) fn natural_placed(
        &mut self,
        state: BlockState,
        pos: Pos,
        old: BlockState,
    ) {
        match state.block().shape_rule() {
            ShapeRule::Fire => self.fire_placed(state, pos, old),
            ShapeRule::SoulFire => self.soul_fire_placed(state, pos, old),
            _ => self.coral_placed(state, pos),
        }
    }

    pub(in crate::world) fn natural_tick(&mut self, state: BlockState, pos: Pos) {
        if state.block().random_tick_rule() == RandomTickRule::DriedGhast {
            return self.dried_ghast_tick(state, pos);
        }
        match state.block().shape_rule() {
            ShapeRule::Farmland => self.farmland_tick(state, pos),
            ShapeRule::Leaves => self.leaves_tick(state, pos),
            ShapeRule::Fire => self.fire_tick(state, pos),
            ShapeRule::Coral | ShapeRule::CoralPlant | ShapeRule::CoralWallFan => {
                self.coral_tick(state, pos)
            }
            _ => self.plant_tick(state, pos),
        }
    }
}
