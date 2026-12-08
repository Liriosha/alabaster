mod dimensions;
mod free;
mod inside;
mod level;
mod wall;

pub use calcite_physics::{Aabb, horizontal_squared, length_squared};
pub use dimensions::Dimensions;
pub use free::free_position;
pub use inside::{Intersection, Movement, Walker, final_movements, record_movement};
pub use level::{
    Fluids, LevelView, LoadedLevel, Mover, block_collisions, block_floor_height,
    can_stand_on_in_chunk, ceiling_from, collide, collides_with_anything_new, contains_any_liquid,
    contains_any_liquid_in, contains_any_liquid_in_chunk, find_supporting_block, no_collision,
    no_collision_for, no_collision_in, no_collision_in_chunk, no_collision_in_for,
    no_collision_without, no_entity_collision, only_air, standing_floor_height,
};
pub use wall::in_wall;
