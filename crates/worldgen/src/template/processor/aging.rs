use std::sync::LazyLock;

use crate::tags::BlockTag;
use calcite_data::{Block, BlockState};
use calcite_random::RandomSource;

use crate::template::states::{block, parse, value, with};
use crate::template::tuning::{Aging, aging};

static STAIRS: LazyLock<BlockTag> = LazyLock::new(|| BlockTag::load("minecraft:stairs"));
static SLABS: LazyLock<BlockTag> = LazyLock::new(|| BlockTag::load("minecraft:slabs"));
static WALLS: LazyLock<BlockTag> = LazyLock::new(|| BlockTag::load("minecraft:walls"));
const HORIZONTAL: [&str; 4] = ["north", "east", "south", "west"];
const HALVES: [&str; 2] = ["top", "bottom"];

struct Resolved {
    full: Vec<Block>,
    cracked: BlockState,
    mossy: BlockState,
    stairs: Block,
    mossy_stairs: Block,
    plain_slabs: [BlockState; 2],
    mossy_slab: Block,
    mossy_wall: Block,
    obsidian: Block,
    crying_obsidian: BlockState,
    blackstone: Vec<(Block, Block)>,
}

fn resolved() -> &'static Resolved {
    static RESOLVED: LazyLock<Resolved> = LazyLock::new(|| {
        let Aging {
            block_age,
            blackstone,
        } = aging();
        Resolved {
            full: block_age
                .full_blocks
                .iter()
                .map(|name| block(name))
                .collect(),
            cracked: parse(&block_age.cracked),
            mossy: parse(&block_age.mossy),
            stairs: block(&block_age.stairs),
            mossy_stairs: block(&block_age.mossy_stairs),
            plain_slabs: [
                parse(&block_age.plain_slabs[0]),
                parse(&block_age.plain_slabs[1]),
            ],
            mossy_slab: block(&block_age.mossy_slab),
            mossy_wall: block(&block_age.mossy_wall),
            obsidian: block(&block_age.obsidian),
            crying_obsidian: parse(&block_age.crying_obsidian),
            blackstone: blackstone
                .iter()
                .map(|(from, to)| (block(from), block(to)))
                .collect(),
        }
    });
    &RESOLVED
}

pub fn with_properties_of(target: Block, source: BlockState) -> BlockState {
    source
        .block()
        .properties()
        .fold(target.default_state(), |state, property| {
            let value = property.values()[source
                .value(property)
                .expect("a state has a value for each of its properties")];
            state.with_named(property.name(), value).unwrap_or(state)
        })
}

fn random_facing_stairs(random: &mut impl RandomSource, stairs: Block) -> BlockState {
    let facing = HORIZONTAL[random.next_int_bounded(4) as usize];
    let half = HALVES[random.next_int_bounded(2) as usize];
    with(with(stairs.default_state(), "facing", facing), "half", half)
}

fn pick(
    random: &mut impl RandomSource,
    mossiness: f32,
    plain: [BlockState; 2],
    mossy: [BlockState; 2],
) -> BlockState {
    let choices = if random.next_float() < mossiness {
        mossy
    } else {
        plain
    };
    choices[random.next_int_bounded(2) as usize]
}

pub fn age(
    state: BlockState,
    mossiness: f32,
    random: &mut impl RandomSource,
) -> Option<BlockState> {
    let resolved = resolved();
    let kind = state.block();
    if resolved.full.contains(&kind) {
        if random.next_float() >= aging().block_age.replace_chance {
            return None;
        }
        let plain = [
            resolved.cracked,
            random_facing_stairs(random, resolved.stairs),
        ];
        let mossy = [
            resolved.mossy,
            random_facing_stairs(random, resolved.mossy_stairs),
        ];
        Some(pick(random, mossiness, plain, mossy))
    } else if STAIRS.contains(kind) {
        if random.next_float() >= aging().block_age.replace_chance {
            return None;
        }
        let mossy = [
            with_properties_of(resolved.mossy_stairs, state),
            resolved.mossy_slab.default_state(),
        ];
        Some(pick(random, mossiness, resolved.plain_slabs, mossy))
    } else if SLABS.contains(kind) {
        (random.next_float() < mossiness).then(|| with_properties_of(resolved.mossy_slab, state))
    } else if WALLS.contains(kind) {
        (random.next_float() < mossiness).then(|| with_properties_of(resolved.mossy_wall, state))
    } else if kind == resolved.obsidian {
        (random.next_float() < aging().block_age.crying_chance).then_some(resolved.crying_obsidian)
    } else {
        None
    }
}

pub fn blackstone(state: BlockState) -> Option<BlockState> {
    let (_, replacement) = resolved()
        .blackstone
        .iter()
        .find(|(from, _)| *from == state.block())?;
    let mut replaced = replacement.default_state();
    for property in ["facing", "half", "type"] {
        if let Some(value) = value(state, property) {
            replaced = replaced.with_named(property, value).unwrap_or(replaced);
        }
    }
    Some(replaced)
}
