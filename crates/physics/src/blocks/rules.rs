use calcite_data::{BlockState, Direction};

use super::block_collision_shape;
use crate::aabb::Aabb;
use crate::context::CollisionContext;
use crate::fluid::FluidState;
use crate::getter::{BlockEntityShape, BlockGetter, MovingPiston};
use crate::shape::{VoxelShape, create, or};
use crate::tables::{
    POWDER_SNOW_FALLING, SCAFFOLDING_BELOW_BLOCK, SCAFFOLDING_STABLE, SCAFFOLDING_UNSTABLE_BOTTOM,
    SHAPES,
};
use crate::tuning::tuning;

const UNSTABLE_BOTTOM: u8 = 1;
const SOURCE: u8 = 1;
const SHULKER_SIZE: f32 = 1.0;
const SHULKER_LID_SCALE: f32 = 0.5;
const SHULKER_CLOSED: f32 = -1.0;

fn named(id: usize) -> VoxelShape {
    VoxelShape::of_static(&SHAPES[id])
}

pub(super) fn scaffolding(detail: u8, pos: [i32; 3], context: &CollisionContext) -> VoxelShape {
    if context.is_placement() {
        VoxelShape::empty()
    } else if context.is_above(&VoxelShape::block(), pos, true) && !context.is_descending() {
        named(SCAFFOLDING_STABLE)
    } else if detail == UNSTABLE_BOTTOM
        && context.is_above(&named(SCAFFOLDING_BELOW_BLOCK), pos, true)
    {
        named(SCAFFOLDING_UNSTABLE_BOTTOM)
    } else {
        VoxelShape::empty()
    }
}

pub(super) fn powder_snow(
    standing: VoxelShape,
    pos: [i32; 3],
    context: &CollisionContext,
) -> VoxelShape {
    let CollisionContext::Entity(_) = context else {
        return VoxelShape::empty();
    };
    let Some(entity) = context.entity().filter(|_| !context.is_placement()) else {
        return VoxelShape::empty();
    };
    if entity.fall_distance > tuning().powder_snow_falling_distance {
        return named(POWDER_SNOW_FALLING);
    }
    if entity.falling_block
        || entity.walks_on_powder_snow
            && context.is_above(&VoxelShape::block(), pos, false)
            && !context.is_descending()
    {
        return standing;
    }
    VoxelShape::empty()
}

pub(super) fn liquid(
    state: BlockState,
    detail: u8,
    getter: &impl BlockGetter,
    pos: [i32; 3],
    context: &CollisionContext,
) -> VoxelShape {
    if context.always_collide_with_fluid() {
        return VoxelShape::block();
    }
    if detail != SOURCE {
        return VoxelShape::empty();
    }
    let Some(entity) = context.entity().filter(|entity| entity.living) else {
        return VoxelShape::empty();
    };
    let [x, y, z] = pos;
    let above = FluidState::of(getter.block_state([x, y + 1, z]));
    if context.is_above(&entity.liquid_shape, pos, true)
        && context.can_stand_on_fluid(above, FluidState::of(state))
    {
        entity.liquid_shape.clone()
    } else {
        VoxelShape::empty()
    }
}

pub(super) fn moving_piston(getter: &impl BlockGetter, pos: [i32; 3]) -> VoxelShape {
    match getter.block_entity_shape(pos) {
        Some(BlockEntityShape::MovingPiston(piston)) => piston_shape(&piston, getter, pos),
        _ => VoxelShape::empty(),
    }
}

fn piston_shape(piston: &MovingPiston, getter: &impl BlockGetter, pos: [i32; 3]) -> VoxelShape {
    let tuning = tuning();
    let is_base = tuning.piston_bases.contains(&piston.moved_state.block());
    let head = if !piston.extending && piston.source && is_base {
        let extended = piston
            .moved_state
            .with_named("extended", "true")
            .expect("piston bases have an extended property");
        block_collision_shape(extended, getter, pos)
    } else {
        VoxelShape::empty()
    };
    let movement = if piston.extending {
        piston.direction
    } else {
        piston.direction.opposite()
    };
    if piston.progress < 1.0 && piston.no_clip == Some(movement) {
        return head;
    }
    let moved = if piston.source {
        let short = piston.extending != (1.0 - piston.progress < tuning.short_progress);
        tuning
            .piston_head
            .default_state()
            .with_named("facing", direction_name(piston.direction))
            .and_then(|state| state.with_named("short", if short { "true" } else { "false" }))
            .expect("the piston head has a facing and a short property")
    } else {
        piston.moved_state
    };
    let extended = if piston.extending {
        piston.progress - 1.0
    } else {
        1.0 - piston.progress
    };
    let delta = piston
        .direction
        .offset()
        .map(|step| f64::from(step as f32 * extended));
    or(
        &head,
        &block_collision_shape(moved, getter, pos).moved(delta),
    )
}

fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

pub(super) fn shulker_box(facing: u8, getter: &impl BlockGetter, pos: [i32; 3]) -> VoxelShape {
    let Some(BlockEntityShape::ShulkerBox {
        progress_old,
        progress,
        ..
    }) = getter.block_entity_shape(pos)
    else {
        return VoxelShape::block();
    };
    let direction = Direction::ALL[usize::from(facing)];
    let opened = SHULKER_LID_SCALE * (progress_old + 1.0 * (progress - progress_old));
    let area = progress_area(direction, SHULKER_CLOSED, opened).moved([0.5, 0.0, 0.5]);
    create(area.min, area.max)
}

pub(super) fn open_shulker_base(
    facing: u8,
    getter: &impl BlockGetter,
    pos: [i32; 3],
) -> Option<Direction> {
    let open = matches!(
        getter.block_entity_shape(pos),
        Some(BlockEntityShape::ShulkerBox { closed: false, .. })
    );
    open.then(|| Direction::ALL[usize::from(facing)].opposite())
}

fn progress_area(direction: Direction, from: f32, to: f32) -> Aabb {
    let half = f64::from(SHULKER_SIZE) * 0.5;
    let size = f64::from(SHULKER_SIZE);
    let bounds = Aabb::new([-half, 0.0, -half], [half, size, half]);
    let highest = f64::from(from.max(to));
    let lowest = f64::from(from.min(to));
    let step = direction.offset().map(f64::from);
    bounds
        .expand_towards(step.map(|step| step * highest * size))
        .contract(step.map(|step| -step * (1.0 + lowest) * size))
}
