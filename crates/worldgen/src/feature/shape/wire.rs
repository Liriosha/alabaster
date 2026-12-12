use std::sync::LazyLock;

use calcite_data::{BlockState, Direction, RedstoneRule};
use calcite_physics::SupportType;

use crate::feature::blocks::{property, with};
use crate::feature::level::LevelReader;

const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];
const POWER: &str = "power";
const UP: &str = "up";
const SIDE: &str = "side";
const NONE: &str = "none";
const HOPPER: &str = "minecraft:hopper";

static POWERS: LazyLock<Vec<u8>> = LazyLock::new(|| {
    (0..BlockState::count())
        .map(|id| read_power(BlockState::from_report_id(id as u16)))
        .collect()
});

pub fn power(state: BlockState) -> i32 {
    POWERS
        .get(usize::from(state.id()))
        .map_or(0, |&power| i32::from(power))
}

fn read_power(state: BlockState) -> u8 {
    if state.block().redstone_rule() != RedstoneRule::Wire {
        return 0;
    }
    property(state, POWER)
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

static POWER_STEPS: LazyLock<Vec<u16>> = LazyLock::new(|| {
    (0..BlockState::count())
        .map(|id| read_power_step(BlockState::from_report_id(id as u16)))
        .collect()
});

fn read_power_step(state: BlockState) -> u16 {
    if state.block().redstone_rule() != RedstoneRule::Wire {
        return 0;
    }
    let unpowered = with(state, POWER, "0");
    let step = with(unpowered, POWER, "1").id() - unpowered.id();
    let stepped = |power: u16| BlockState::from_report_id(unpowered.id() + power * step);
    assert!(
        (0..16).all(|power| stepped(power) == with(state, POWER, &power.to_string())),
        "wire power is one even step of state ids"
    );
    step
}

pub fn with_power(state: BlockState, target: i32) -> BlockState {
    let step = i32::from(POWER_STEPS[usize::from(state.id())]);
    BlockState::from_report_id((i32::from(state.id()) + (target - power(state)) * step) as u16)
}

pub fn update_shape<L: LevelReader + ?Sized>(
    level: &L,
    state: BlockState,
    pos: [i32; 3],
    direction: Direction,
    neighbor: BlockState,
) -> BlockState {
    match direction {
        Direction::Down
            if !can_survive_on_state(level, neighbor, Direction::Down.relative(pos)) =>
        {
            BlockState::AIR
        }
        Direction::Down => state,
        Direction::Up => connection_state(level, state, pos),
        _ => {
            let side = connecting_side(level, pos, direction, can_connect_up(level, pos));
            if is_connected(side) == connected(state, direction) && !is_cross(state) {
                with(state, direction.name(), side)
            } else {
                let cross = HORIZONTAL
                    .iter()
                    .fold(state.block().default_state(), |cross, side| {
                        with(cross, side.name(), SIDE)
                    });
                let cross = with(with_power(cross, power(state)), direction.name(), side);
                connection_state(level, cross, pos)
            }
        }
    }
}

pub fn connection_state<L: LevelReader + ?Sized>(
    level: &L,
    state: BlockState,
    pos: [i32; 3],
) -> BlockState {
    let was_dot = is_dot(state);
    let base = with_power(state.block().default_state(), power(state));
    let mut state = missing_connections(level, base, pos);
    if was_dot && is_dot(state) {
        return state;
    }
    let [north, east, south, west] = HORIZONTAL.map(|direction| connected(state, direction));
    let north_south_empty = !north && !south;
    let east_west_empty = !east && !west;
    if !west && north_south_empty {
        state = with(state, Direction::West.name(), SIDE);
    }
    if !east && north_south_empty {
        state = with(state, Direction::East.name(), SIDE);
    }
    if !north && east_west_empty {
        state = with(state, Direction::North.name(), SIDE);
    }
    if !south && east_west_empty {
        state = with(state, Direction::South.name(), SIDE);
    }
    state
}

fn missing_connections<L: LevelReader + ?Sized>(
    level: &L,
    mut state: BlockState,
    pos: [i32; 3],
) -> BlockState {
    let up = can_connect_up(level, pos);
    for direction in HORIZONTAL {
        if !connected(state, direction) {
            state = with(
                state,
                direction.name(),
                connecting_side(level, pos, direction, up),
            );
        }
    }
    state
}

fn can_connect_up<L: LevelReader + ?Sized>(level: &L, pos: [i32; 3]) -> bool {
    !level.redstone_conductor(level.block(Direction::Up.relative(pos)), pos)
}

fn connecting_side<L: LevelReader + ?Sized>(
    level: &L,
    pos: [i32; 3],
    direction: Direction,
    can_connect_up: bool,
) -> &'static str {
    let relative = direction.relative(pos);
    let state = level.block(relative);
    if can_connect_up {
        let placeable_above = state.block().redstone_rule() == RedstoneRule::TrapDoor
            || can_survive_on_state(level, state, relative);
        if placeable_above && connects_to(level.block(Direction::Up.relative(relative)), None) {
            return if level.face_sturdy(state, relative, direction.opposite(), SupportType::Full) {
                UP
            } else {
                SIDE
            };
        }
    }
    let below = level.block(Direction::Down.relative(relative));
    if !connects_to(state, Some(direction))
        && (level.redstone_conductor(state, relative) || !connects_to(below, None))
    {
        NONE
    } else {
        SIDE
    }
}

fn facing(state: BlockState) -> Option<Direction> {
    property(state, "facing").and_then(Direction::from_name)
}

fn connects_to(state: BlockState, direction: Option<Direction>) -> bool {
    match state.block().redstone_rule() {
        RedstoneRule::Wire => true,
        RedstoneRule::Repeater => {
            let facing = facing(state);
            direction.is_some_and(|direction| {
                facing == Some(direction) || facing == Some(direction.opposite())
            })
        }
        RedstoneRule::Observer => direction.is_some() && facing(state) == direction,
        _ => state.is_signal_source() && direction.is_some(),
    }
}

pub fn can_survive_on<L: LevelReader + ?Sized>(level: &L, pos: [i32; 3]) -> bool {
    can_survive_on_state(level, level.block(pos), pos)
}

fn can_survive_on_state<L: LevelReader + ?Sized>(
    level: &L,
    state: BlockState,
    pos: [i32; 3],
) -> bool {
    level.face_sturdy(state, pos, Direction::Up, SupportType::Full)
        || state.block().name() == HOPPER
}

struct Sides {
    names: Vec<&'static str>,
    of_states: Vec<[u8; 6]>,
}

static SIDES: LazyLock<Sides> = LazyLock::new(|| {
    let mut names = vec![NONE];
    let of_states = (0..BlockState::count())
        .map(|id| {
            Direction::ALL.map(|direction| {
                let name = property(BlockState::from_report_id(id as u16), direction.name())
                    .unwrap_or(NONE);
                let index = names
                    .iter()
                    .position(|&known| known == name)
                    .unwrap_or_else(|| {
                        names.push(name);
                        names.len() - 1
                    });
                u8::try_from(index).expect("few values among the properties named after directions")
            })
        })
        .collect();
    Sides { names, of_states }
});

fn side_index(state: BlockState, direction: Direction) -> usize {
    usize::from(SIDES.of_states[usize::from(state.id())][direction as usize])
}

pub fn side(state: BlockState, direction: Direction) -> &'static str {
    SIDES.names[side_index(state, direction)]
}

fn is_connected(side: &str) -> bool {
    side != NONE
}

pub fn connected(state: BlockState, direction: Direction) -> bool {
    side_index(state, direction) != 0
}

fn is_cross(state: BlockState) -> bool {
    HORIZONTAL
        .iter()
        .all(|&direction| connected(state, direction))
}

fn is_dot(state: BlockState) -> bool {
    !HORIZONTAL
        .iter()
        .any(|&direction| connected(state, direction))
}
