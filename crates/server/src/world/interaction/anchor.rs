use std::sync::LazyLock;

use calcite_data::{BlockState, Direction};
use calcite_items::ItemStack;

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_ALL, item_named, sound_event};
use super::super::game_events::{BLOCK_CHANGE, Context, Source};
use super::using::{BlockUse, Hand, Outcome};
use super::{Effect, value, with};

const CHARGE: &str = "charges";
const MAX_CHARGE: i32 = 4;
const FLOWING_AMOUNT: u8 = 2;
const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

static GLOWSTONE: LazyLock<u32> = LazyLock::new(|| item_named("minecraft:glowstone"));
static CHARGE_SOUND: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.respawn_anchor.charge"));

fn charges(state: BlockState) -> i32 {
    value(state, CHARGE)
        .and_then(|charge| charge.parse().ok())
        .unwrap_or(0)
}

fn is_fuel(stack: Option<&ItemStack>) -> bool {
    stack.is_some_and(|stack| stack.item == *GLOWSTONE)
}

impl Level {
    pub(in crate::world) fn charge_anchor(
        &mut self,
        state: BlockState,
        pos: Pos,
        source: Option<Source>,
    ) {
        let charged = with(state, CHARGE, &(charges(state) + 1).to_string());
        self.set_block(pos, charged, UPDATE_ALL);
        self.block_game_event(BLOCK_CHANGE, pos, Context::of(source, Some(charged)));
        self.play_sound(*CHARGE_SOUND, pos, 1.0, 1.0);
    }
}

impl Level {
    pub fn detonate_anchor(&mut self, pos: Pos) -> bool {
        self.remove_block(pos);
        let flows_in = HORIZONTAL
            .iter()
            .any(|direction| self.water_would_flow(direction.relative(pos)));
        flows_in || self.block(Direction::Up.relative(pos)).fluid().is_water()
    }

    fn water_would_flow(&self, pos: Pos) -> bool {
        let fluid = self.block(pos).fluid_state();
        if !fluid.kind().is_water() {
            return false;
        }
        if fluid.is_source() {
            return true;
        }
        fluid.amount() >= FLOWING_AMOUNT
            && !self.block(Direction::Down.relative(pos)).fluid().is_water()
    }
}

pub fn fuel_anchor(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    let chargeable = charges(state) < MAX_CHARGE;
    if !is_fuel(hand.held) || !chargeable {
        return if hand.main && is_fuel(hand.offhand) && chargeable {
            BlockUse::Pass
        } else {
            BlockUse::TryEmptyHand
        };
    }
    level.charge_anchor(state, pos, hand.source);
    level.drain_events(effects);
    BlockUse::Used(Outcome {
        consumes_held: true,
        ..Outcome::default()
    })
}

pub fn use_anchor(state: BlockState) -> BlockUse {
    if charges(state) == 0 {
        BlockUse::Pass
    } else {
        BlockUse::PlayerSide
    }
}
