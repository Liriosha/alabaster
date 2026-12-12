use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};
use calcite_physics::SupportType;

use super::{ShapeClass, ShapeLevel, Update};
use crate::feature::blocks::{block, flag, property, with, with_flag};
use crate::feature::level::LevelReader;
use crate::feature::traits::{FluidKind, fluid};
use crate::tags::{BlockTag, fluid_tag};

const OBSERVER_DELAY: i32 = 2;
const SCAFFOLDING_DELAY: i32 = 1;
const BUBBLE_CHECK_PERIOD: i32 = 5;
const CONCRETE_SIDES: [Direction; 5] = [
    Direction::Up,
    Direction::North,
    Direction::South,
    Direction::West,
    Direction::East,
];

static BUBBLE_COLUMN: LazyLock<Block> = LazyLock::new(|| block("minecraft:bubble_column"));
static TRIPWIRE: LazyLock<Block> = LazyLock::new(|| block("minecraft:tripwire"));
static TRIPWIRE_HOOK: LazyLock<Block> = LazyLock::new(|| block("minecraft:tripwire_hook"));
static PUSH_UP: LazyLock<BlockTag> =
    LazyLock::new(|| BlockTag::load("minecraft:enables_bubble_column_push_up"));
static DRAG_DOWN: LazyLock<BlockTag> =
    LazyLock::new(|| BlockTag::load("minecraft:enables_bubble_column_drag_down"));

pub(super) fn update_shape<L: ShapeLevel + ?Sized>(
    update: &Update,
    level: &mut L,
    class: ShapeClass,
    state: BlockState,
) -> Option<BlockState> {
    let position = update.position;
    let direction = update.direction;
    let neighbor = update.neighbor;
    match class {
        ShapeClass::PressurePlate => (direction == Direction::Down
            && !update.survives(level, state))
        .then_some(BlockState::AIR),
        ShapeClass::Comparator => (direction == Direction::Down
            && !level.face_sturdy(
                neighbor,
                direction.relative(position),
                Direction::Up,
                SupportType::Rigid,
            ))
        .then_some(BlockState::AIR),
        ShapeClass::Repeater => {
            if direction == Direction::Down
                && !level.face_sturdy(
                    neighbor,
                    direction.relative(position),
                    Direction::Up,
                    SupportType::Rigid,
                )
            {
                return Some(BlockState::AIR);
            }
            let facing = property(state, "facing")
                .and_then(Direction::from_name)
                .expect("a repeater faces a direction");
            (direction.axis() != facing.axis()).then(|| {
                with_flag(
                    state,
                    "locked",
                    alternate_signal(level, state, position, true) > 0,
                )
            })
        }
        ShapeClass::Observer => {
            let facing = property(state, "facing").and_then(Direction::from_name);
            let idle = !flag(state, "powered") && !level.has_block_tick(position, state.block());
            if facing == Some(direction) && idle {
                level.schedule_block_tick(position, state.block(), OBSERVER_DELAY);
            }
            None
        }
        ShapeClass::Scaffolding => {
            update.waterlogged_tick(level, state);
            level.schedule_block_tick(position, state.block(), SCAFFOLDING_DELAY);
            Some(state)
        }
        ShapeClass::BubbleColumn => {
            level.schedule_fluid_tick(position, FluidKind::Water);
            let rises = direction == Direction::Up
                && neighbor.block() != state.block()
                && bubble_column_can_occupy(neighbor);
            if !update.survives(level, state) || direction == Direction::Down || rises {
                level.schedule_block_tick(position, state.block(), BUBBLE_CHECK_PERIOD);
            }
            None
        }
        ShapeClass::ConcretePowder => {
            let concrete = concrete_powder_shape(level, state, position);
            (concrete != state).then_some(concrete)
        }
        ShapeClass::NoteBlock => {
            (!direction.is_horizontal()).then(|| note_instrument(level, state, position))
        }
        ShapeClass::Tripwire => direction.is_horizontal().then(|| {
            with_flag(
                state,
                direction.name(),
                tripwire_connects(neighbor, direction),
            )
        }),
        other => unreachable!("{other:?} isn't a mechanism's shape class"),
    }
}

pub fn alternate_signal<L: ShapeLevel + ?Sized>(
    level: &L,
    state: BlockState,
    position: [i32; 3],
    only_diodes: bool,
) -> i32 {
    let Some(facing) = property(state, "facing").and_then(Direction::from_name) else {
        return 0;
    };
    let (clockwise, counter_clockwise) = (facing.clockwise(), facing.counter_clockwise());
    let right = level.control_input_signal(clockwise.relative(position), clockwise, only_diodes);
    right.max(level.control_input_signal(
        counter_clockwise.relative(position),
        counter_clockwise,
        only_diodes,
    ))
}

pub fn bubble_column_survives<L: LevelReader + ?Sized>(level: &L, position: [i32; 3]) -> bool {
    let under = level.block(Direction::Down.relative(position)).block();
    under == *BUBBLE_COLUMN || PUSH_UP.contains(under) || DRAG_DOWN.contains(under)
}

pub fn bubble_column_can_occupy(state: BlockState) -> bool {
    if state.block() == *BUBBLE_COLUMN {
        return true;
    }
    let own = fluid(state);
    let occupiable = fluid_tag("minecraft:bubble_column_can_occupy").contains(&(own.kind as u32));
    occupiable && state.is_liquid_block() && own.is_source() && own.amount == 8
}

pub fn concrete_powder_shape<L: LevelReader + ?Sized>(
    level: &L,
    state: BlockState,
    position: [i32; 3],
) -> BlockState {
    let touches = CONCRETE_SIDES.iter().any(|&side| {
        let neighbor = level.block(side.relative(position));
        fluid(neighbor).is_water() && !neighbor.is_face_sturdy(side.opposite())
    });
    match state.block().turns_into() {
        Some(concrete) if touches => concrete.default_state(),
        _ => state,
    }
}

pub fn note_instrument<L: LevelReader + ?Sized>(
    level: &L,
    state: BlockState,
    position: [i32; 3],
) -> BlockState {
    let above = level
        .block(Direction::Up.relative(position))
        .block()
        .instrument();
    if above.works_above_note_block {
        return with(state, "instrument", above.name);
    }
    let below = level
        .block(Direction::Down.relative(position))
        .block()
        .instrument();
    with(
        state,
        "instrument",
        if below.works_above_note_block {
            "harp"
        } else {
            below.name
        },
    )
}

pub fn tripwire_connects(neighbor: BlockState, direction: Direction) -> bool {
    if neighbor.block() == *TRIPWIRE_HOOK {
        return property(neighbor, "facing").and_then(Direction::from_name)
            == Some(direction.opposite());
    }
    neighbor.block() == *TRIPWIRE
}
