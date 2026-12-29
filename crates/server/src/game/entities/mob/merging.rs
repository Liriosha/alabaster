use super::happy_ghast_life;
use super::hostile::{cube_after_merge, cube_before_merge};
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;

pub struct MergeMarks {
    cube: Option<(i32, bool)>,
    still_timeout: Option<i32>,
    was_baby: bool,
}

pub fn before_merge(entity: &Entity) -> MergeMarks {
    MergeMarks {
        cube: cube_before_merge(entity),
        still_timeout: happy_ghast_life::still_timeout(entity),
        was_baby: super::state(entity).is_some_and(super::MobState::baby),
    }
}

pub fn after_merge(entity: &mut Entity, marks: MergeMarks, effects: &mut Vec<Effect>) {
    if let Some(cube) = marks.cube {
        cube_after_merge(entity, cube, effects);
    }
    if let Some(timeout) = marks.still_timeout {
        happy_ghast_life::merged(entity, timeout, effects);
    }
    effects.extend(super::grew_up(entity, marks.was_baby));
}
