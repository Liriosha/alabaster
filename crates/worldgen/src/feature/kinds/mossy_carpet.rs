use calcite_data::{Block, BlockState, Direction};

use crate::feature::blocks::{HORIZONTAL, block, flag, property, with, with_flag};
use crate::feature::level::{FeatureLevel, LevelReader};
use crate::feature::survive::can_attach_to;
use crate::feature::traits::can_be_replaced;

const UPDATE_CLIENTS: u32 = 2;

fn carpet() -> Block {
    block("minecraft:pale_moss_carpet")
}

fn side(state: BlockState, direction: Direction) -> &'static str {
    property(state, direction.name()).expect("a pale moss carpet has four sides")
}

pub fn has_faces(state: BlockState) -> bool {
    flag(state, "bottom")
        || HORIZONTAL
            .iter()
            .any(|&direction| side(state, direction) != "none")
}

pub fn can_survive<L: LevelReader + ?Sized>(
    state: BlockState,
    region: &L,
    position: [i32; 3],
) -> bool {
    let below = region.block(Direction::Down.relative(position));
    if flag(state, "bottom") {
        !below.is_air()
    } else {
        below.block() == carpet() && flag(below, "bottom")
    }
}

pub fn updated<L: LevelReader + ?Sized>(
    mut state: BlockState,
    region: &L,
    position: [i32; 3],
    create_sides: bool,
) -> BlockState {
    let create_sides = create_sides || flag(state, "bottom");
    let mut above = None;
    let mut below = None;
    for direction in HORIZONTAL {
        let supported = can_attach_to(region, direction, position);
        let mut value = if !supported {
            "none"
        } else if create_sides {
            "low"
        } else {
            side(state, direction)
        };
        if value == "low" {
            let over = *above.get_or_insert_with(|| region.block(Direction::Up.relative(position)));
            if over.block() == carpet() && side(over, direction) != "none" && !flag(over, "bottom")
            {
                value = "tall";
            }
            if !flag(state, "bottom") {
                let under =
                    *below.get_or_insert_with(|| region.block(Direction::Down.relative(position)));
                if under.block() == carpet() && side(under, direction) == "none" {
                    value = "none";
                }
            }
        }
        state = with(state, direction.name(), value);
    }
    state
}

fn topper<L: FeatureLevel>(
    region: &mut L,
    random: &mut L::Random,
    position: [i32; 3],
) -> BlockState {
    topper_with(region, position, |region| region.next_level_boolean(random))
}

pub fn topper_with<L: LevelReader>(
    level: &mut L,
    position: [i32; 3],
    mut side_survives: impl FnMut(&mut L) -> bool,
) -> BlockState {
    let above = Direction::Up.relative(position);
    let previous = level.block(above);
    let carpet_above = previous.block() == carpet();
    if carpet_above && flag(previous, "bottom") || !carpet_above && !can_be_replaced(previous) {
        return BlockState::AIR;
    }
    let base = with_flag(carpet().default_state(), "bottom", false);
    let mut state = updated(base, level, above, true);
    for direction in HORIZONTAL {
        if side(state, direction) != "none" && !side_survives(level) {
            state = with(state, direction.name(), "none");
        }
    }
    if has_faces(state) && state != previous {
        state
    } else {
        BlockState::AIR
    }
}

pub fn place_at<L: FeatureLevel>(region: &mut L, random: &mut L::Random, position: [i32; 3]) {
    let adjusted = updated(carpet().default_state(), region, position, true);
    region.set_block(random, position, adjusted, UPDATE_CLIENTS);
    let top = topper(region, random, position);
    if !top.is_air() {
        region.set_block(
            random,
            Direction::Up.relative(position),
            top,
            UPDATE_CLIENTS,
        );
        let bottom = updated(adjusted, region, position, true);
        region.set_block(random, position, bottom, UPDATE_CLIENTS);
    }
}
