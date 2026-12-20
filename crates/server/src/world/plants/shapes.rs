use calcite_data::BlockState;
use calcite_worldgen::feature::shape::{ShapeClass, shape_classes};
use calcite_worldgen::feature::survive::can_survive;

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_LIMIT};

fn ticks_to_survive(class: &ShapeClass) -> bool {
    matches!(
        class,
        ShapeClass::TickUnlessSurvives
            | ShapeClass::BambooStalk
            | ShapeClass::PlantHead
            | ShapeClass::PlantBody
            | ShapeClass::ChorusPlant
            | ShapeClass::ChorusFlower
            | ShapeClass::BigDripleafStem
    )
}

impl Level {
    pub(in crate::world) fn plant_tick(&mut self, state: BlockState, pos: Pos) {
        if shape_classes(state.block()).iter().any(ticks_to_survive)
            && !can_survive(state, self, pos)
        {
            self.destroy_block(pos, true, UPDATE_LIMIT);
        }
    }
}
