use std::sync::LazyLock;

use calcite_data::BlockState;
use calcite_items::{ItemStack, Patch};
use calcite_loot::{EntityFacts, EntityParams};
use calcite_random::RandomSource;

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_ALL, item_named, sound_event};
use super::super::drops::{LootSite, center};
use super::super::fuel::Resolvable;
use super::super::game_events::{BLOCK_CHANGE, Context, Source};
use super::super::loot_thrown::LootThrown;
use super::using::{BlockUse, Hand, Outcome};
use super::{Effect, value, with};
use crate::crash_report::{TICKING_ENTITY, crash};

const LEVEL: &str = "level";
pub(in crate::world) const READY: i32 = 8;
pub(in crate::world) const FULL: i32 = 7;
const READY_DELAY: i32 = 20;
const FILL_EVENT: i32 = 1500;
pub(in crate::world) const COMPOSTABLE: &str = "minecraft:compostable";
const OUTPUT_HEIGHT: f64 = 1.01;
const OUTPUT_SPREAD: f32 = 0.7;
const VILLAGER_COMPOST_ITEMS: i32 = 20;
const VILLAGER_KEPT_STACK: i32 = 10;

pub(in crate::world) static BONE_MEAL: LazyLock<u32> =
    LazyLock::new(|| item_named("minecraft:bone_meal"));
static COMPOSTER_BLOCK: LazyLock<calcite_data::Block> =
    LazyLock::new(|| super::super::blocks::named("minecraft:composter"));
static VILLAGER_COMPOSTABLES: LazyLock<[u32; 2]> = LazyLock::new(|| {
    [
        item_named("minecraft:wheat_seeds"),
        item_named("minecraft:beetroot_seeds"),
    ]
});
static EMPTY: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:block.composter.empty"));
static READY_SOUND: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.composter.ready"));

pub(in crate::world) fn fill_level(state: BlockState) -> i32 {
    value(state, LEVEL)
        .and_then(|level| level.parse().ok())
        .unwrap_or(0)
}

fn with_level(state: BlockState, level: i32) -> BlockState {
    with(state, LEVEL, &level.to_string())
}

pub fn compost(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    let fill = fill_level(state);
    let Some(stack) = hand
        .held
        .filter(|stack| stack.component(COMPOSTABLE).is_some())
    else {
        return BlockUse::TryEmptyHand;
    };
    if fill >= READY {
        return BlockUse::TryEmptyHand;
    }
    if fill >= FULL {
        return BlockUse::Used(Outcome::default());
    }
    if let Err(thrown) = level.compost_one(state, pos, stack, hand.source, hand.user) {
        return BlockUse::Threw(thrown);
    }
    level.drain_events(effects);
    BlockUse::Used(Outcome {
        item_used: Some(stack.item),
        consumes_held: true,
        ..Outcome::default()
    })
}

pub fn extract(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    source: Option<Source>,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    if fill_level(state) != READY {
        return BlockUse::Pass;
    }
    level.extract_produce(state, pos, source);
    level.drain_events(effects);
    BlockUse::Used(Outcome::default())
}

impl Level {
    fn extract_produce(
        &mut self,
        state: BlockState,
        pos: Pos,
        source: Option<Source>,
    ) -> BlockState {
        let [x, y, z] = pos.map(f64::from);
        let offset_x = f64::from((self.random.next_float() - 0.5) * OUTPUT_SPREAD);
        let offset_z = f64::from((self.random.next_float() - 0.5) * OUTPUT_SPREAD);
        let position = [x + 0.5 + offset_x, y + OUTPUT_HEIGHT, z + 0.5 + offset_z];
        self.drop_item(position, ItemStack::new(*BONE_MEAL, 1, Patch::default()));
        let emptied = self.empty_composter(state, pos, source);
        self.play_sound(*EMPTY, pos, 1.0, 1.0);
        emptied
    }

    pub fn villager_compost(
        &mut self,
        pos: Pos,
        slots: &mut [Option<ItemStack>],
        source: Option<Source>,
        user: &EntityFacts,
    ) {
        let mut state = self.block(pos);
        if state.block() != *COMPOSTER_BLOCK {
            return;
        }
        if fill_level(state) == READY {
            state = self.extract_produce(state, pos, source);
        }
        let mut remaining = VILLAGER_COMPOST_ITEMS;
        let mut seen = [0; 2];
        let mut current = state;
        for slot in (0..slots.len()).rev() {
            if remaining <= 0 {
                break;
            }
            let Some(stack) = slots[slot].as_mut() else {
                continue;
            };
            let Some(index) = VILLAGER_COMPOSTABLES
                .iter()
                .position(|item| *item == stack.item)
            else {
                continue;
            };
            let count = stack.count;
            seen[index] += count;
            let used = (seen[index] - VILLAGER_KEPT_STACK)
                .min(remaining)
                .min(count);
            if used <= 0 {
                continue;
            }
            remaining -= used;
            for _ in 0..used {
                if fill_level(current) < FULL && stack.component(COMPOSTABLE).is_some() {
                    current = self
                        .add_layer(current, pos, stack, source, Some(user))
                        .unwrap_or_else(|thrown| crash(TICKING_ENTITY, thrown.line()));
                    stack.count -= 1;
                }
                if fill_level(current) == FULL {
                    self.level_event(FILL_EVENT, pos, i32::from(current != state));
                    slots
                        .iter_mut()
                        .for_each(|slot| *slot = slot.take().filter(|stack| stack.count > 0));
                    return;
                }
            }
        }
        slots
            .iter_mut()
            .for_each(|slot| *slot = slot.take().filter(|stack| stack.count > 0));
        self.level_event(FILL_EVENT, pos, i32::from(current != state));
    }

    pub(in crate::world) fn compost_one(
        &mut self,
        state: BlockState,
        pos: Pos,
        stack: &ItemStack,
        source: Option<Source>,
        user: Option<&EntityFacts>,
    ) -> Result<(), LootThrown> {
        let placed = self.add_layer(state, pos, stack, source, user)?;
        self.level_event(FILL_EVENT, pos, i32::from(placed != state));
        Ok(())
    }

    pub(in crate::world) fn empty_composter(
        &mut self,
        state: BlockState,
        pos: Pos,
        source: Option<Source>,
    ) -> BlockState {
        let emptied = with_level(state, 0);
        self.set_block(pos, emptied, UPDATE_ALL);
        self.block_game_event(BLOCK_CHANGE, pos, Context::of(source, Some(emptied)));
        emptied
    }

    fn add_layer(
        &mut self,
        state: BlockState,
        pos: Pos,
        compostable: &ItemStack,
        source: Option<Source>,
        user: Option<&EntityFacts>,
    ) -> Result<BlockState, LootThrown> {
        let fill = fill_level(state);
        let entity = || {
            user.map(|user| EntityParams {
                this_absent: true,
                interacting_entity: Some(user.clone()),
                ..EntityParams::default()
            })
        };
        let site = |_: &Level| LootSite {
            origin: center(pos),
            entity: entity(),
            block: Some((state, None)),
        };
        let added = self.resolved_int(
            compostable,
            Resolvable {
                component: COMPOSTABLE,
                index: 0,
            },
            site,
            0,
        )?;
        if added <= 0 {
            return Ok(state);
        }
        let placed = with_level(state, (fill + added).clamp(0, FULL));
        self.set_block(pos, placed, UPDATE_ALL);
        self.block_game_event(BLOCK_CHANGE, pos, Context::of(source, Some(placed)));
        if fill_level(placed) == FULL {
            self.schedule_tick(pos, state.block(), READY_DELAY);
        }
        Ok(placed)
    }

    pub(in crate::world) fn composter_placed(&mut self, state: BlockState, pos: Pos) {
        if fill_level(state) == FULL {
            self.schedule_tick(pos, state.block(), READY_DELAY);
        }
    }

    pub(in crate::world) fn composter_tick(&mut self, state: BlockState, pos: Pos) {
        if fill_level(state) == FULL {
            self.set_block(pos, with_level(state, READY), UPDATE_ALL);
            self.play_sound(*READY_SOUND, pos, 1.0, 1.0);
        }
    }
}
