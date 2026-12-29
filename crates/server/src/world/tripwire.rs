use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};
use calcite_random::RandomSource;

use super::Level;
use super::blocks::{Pos, UPDATE_ALL, named, sound_event};
use super::game_events::Context;
use super::interaction::{facing, is_true, with, with_bool};

const POWERED: &str = "powered";
const ATTACHED: &str = "attached";
const DISARMED: &str = "disarmed";
const FACING: &str = "facing";
const MAX_DISTANCE: i32 = 42;
const RECHECK_DELAY: i32 = 10;
const SOURCE_SIDES: [Direction; 2] = [Direction::South, Direction::West];
const VOLUME: f32 = 0.4;
const CLICK_ON_PITCH: f32 = 0.6;
const CLICK_OFF_PITCH: f32 = 0.5;
const ATTACH_PITCH: f32 = 0.7;
const DETACH_PITCH: f32 = 1.2;
const DETACH_SPREAD: f32 = 0.2;
const DETACH_BASE: f32 = 0.9;
const BLOCK_ACTIVATE: &str = "minecraft:block_activate";
const BLOCK_DEACTIVATE: &str = "minecraft:block_deactivate";
const BLOCK_ATTACH: &str = "minecraft:block_attach";
const BLOCK_DETACH: &str = "minecraft:block_detach";

static HOOK: LazyLock<Block> = LazyLock::new(|| named("minecraft:tripwire_hook"));
static WIRE: LazyLock<Block> = LazyLock::new(|| named("minecraft:tripwire"));
static CLICK_ON: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:block.tripwire.click_on"));
static CLICK_OFF: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.tripwire.click_off"));
static ATTACH: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:block.tripwire.attach"));
static DETACH: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:block.tripwire.detach"));

struct Change {
    pos: Pos,
    attached: bool,
    powered: bool,
    was_attached: bool,
    was_powered: bool,
}

impl Level {
    pub(in crate::world) fn tripwire_placed(
        &mut self,
        state: BlockState,
        pos: Pos,
        old: BlockState,
    ) {
        if old.block() != state.block() {
            self.update_wire_source(pos, state);
        }
    }

    pub(in crate::world) fn tripwire_removed(&mut self, state: BlockState, pos: Pos, moved: bool) {
        if !moved {
            self.update_wire_source(pos, with_bool(state, POWERED, true));
        }
    }

    pub(in crate::world) fn tripwire_tick(&mut self, pos: Pos) {
        let state = self.block(pos);
        if is_true(state, POWERED) && state.block() == *WIRE {
            self.check_wire_pressed(pos);
        }
    }

    fn check_wire_pressed(&mut self, pos: Pos) {
        let pressed = self.wire_occupied(pos);
        self.update_wire_pressed(pos, pressed);
    }

    pub(in crate::world) fn update_wire_pressed(&mut self, pos: Pos, pressed: bool) {
        let state = self.block(pos);
        let was_pressed = is_true(state, POWERED);
        if pressed != was_pressed {
            let changed = with_bool(state, POWERED, pressed);
            self.set_block(pos, changed, UPDATE_ALL);
            self.update_wire_source(pos, changed);
        }
        if pressed {
            self.schedule_tick(pos, state.block(), RECHECK_DELAY);
        } else if was_pressed {
            self.schedule_tick(pos, state.block(), 1);
        }
    }

    fn update_wire_source(&mut self, pos: Pos, state: BlockState) {
        for direction in SOURCE_SIDES {
            for distance in 1..MAX_DISTANCE {
                let test = offset(pos, direction, distance);
                let found = self.block(test);
                if found.block() == *HOOK {
                    if facing(found) == Some(direction.opposite()) {
                        self.calculate_hook(test, found, false, true, distance, Some(state));
                    }
                    break;
                }
                if found.block() != *WIRE {
                    break;
                }
            }
        }
    }

    pub(in crate::world) fn hook_tick(&mut self, state: BlockState, pos: Pos) {
        self.calculate_hook(pos, state, false, true, -1, None);
    }

    pub(in crate::world) fn hook_removed(&mut self, state: BlockState, pos: Pos, moved: bool) {
        if !moved {
            self.hook_detached(state, pos);
        }
    }

    fn hook_detached(&mut self, state: BlockState, pos: Pos) {
        let powered = is_true(state, POWERED);
        if is_true(state, ATTACHED) || powered {
            self.calculate_hook(pos, state, true, false, -1, None);
        }
        if powered && let Some(direction) = facing(state) {
            self.notify_hook_neighbors(state.block(), pos, direction);
        }
    }

    pub(in crate::world) fn calculate_hook(
        &mut self,
        pos: Pos,
        state: BlockState,
        destroyed: bool,
        can_update: bool,
        source: i32,
        source_state: Option<BlockState>,
    ) {
        let Some(direction) = facing(state) else {
            return;
        };
        let (was_attached, was_powered) = (is_true(state, ATTACHED), is_true(state, POWERED));
        let block = state.block();
        let mut attached = !destroyed;
        let mut powered = false;
        let mut receiver = 0;
        let mut wires: Vec<Option<BlockState>> = vec![None; MAX_DISTANCE as usize];
        for distance in 1..MAX_DISTANCE {
            let mut wire = self.block(offset(pos, direction, distance));
            if wire.block() == *HOOK {
                if facing(wire) == Some(direction.opposite()) {
                    receiver = distance;
                }
                break;
            }
            if wire.block() != *WIRE && distance != source {
                attached = false;
                continue;
            }
            if distance == source {
                wire = source_state.unwrap_or(wire);
            }
            let armed = !is_true(wire, DISARMED);
            powered |= armed && is_true(wire, POWERED);
            wires[distance as usize] = Some(wire);
            if distance == source {
                self.schedule_tick(pos, block, RECHECK_DELAY);
                attached &= armed;
            }
        }
        attached &= receiver > 1;
        powered &= attached;
        let placed = with_bool(
            with_bool(block.default_state(), ATTACHED, attached),
            POWERED,
            powered,
        );
        if receiver > 0 {
            let other = offset(pos, direction, receiver);
            let opposite = direction.opposite();
            self.set_block(other, with(placed, FACING, opposite.name()), UPDATE_ALL);
            self.notify_hook_neighbors(block, other, opposite);
            if self.block(pos).block() != *HOOK {
                self.hook_detached(placed, pos);
                return;
            }
            self.emit_hook_state(&Change {
                pos: other,
                attached,
                powered,
                was_attached,
                was_powered,
            });
        }
        self.emit_hook_state(&Change {
            pos,
            attached,
            powered,
            was_attached,
            was_powered,
        });
        if !destroyed {
            self.set_block(pos, with(placed, FACING, direction.name()), UPDATE_ALL);
            if can_update {
                self.notify_hook_neighbors(block, pos, direction);
            }
        }
        if was_attached != attached {
            for distance in 1..receiver {
                let test = offset(pos, direction, distance);
                let Some(wire) = wires[distance as usize] else {
                    continue;
                };
                let current = self.block(test).block();
                if current == *WIRE || current == *HOOK {
                    self.set_block(test, with_bool(wire, ATTACHED, attached), UPDATE_ALL);
                }
            }
        }
    }

    fn emit_hook_state(&mut self, change: &Change) {
        let pos = change.pos;
        if change.powered && !change.was_powered {
            self.play_sound(*CLICK_ON, pos, VOLUME, CLICK_ON_PITCH);
            self.block_game_event(BLOCK_ACTIVATE, pos, Context::default());
        } else if !change.powered && change.was_powered {
            self.play_sound(*CLICK_OFF, pos, VOLUME, CLICK_OFF_PITCH);
            self.block_game_event(BLOCK_DEACTIVATE, pos, Context::default());
        } else if change.attached && !change.was_attached {
            self.play_sound(*ATTACH, pos, VOLUME, ATTACH_PITCH);
            self.block_game_event(BLOCK_ATTACH, pos, Context::default());
        } else if !change.attached && change.was_attached {
            let pitch = DETACH_PITCH / (self.random.next_float() * DETACH_SPREAD + DETACH_BASE);
            self.play_sound(*DETACH, pos, VOLUME, pitch);
            self.block_game_event(BLOCK_DETACH, pos, Context::default());
        }
    }

    fn notify_hook_neighbors(&mut self, block: Block, pos: Pos, direction: Direction) {
        let front = direction.opposite();
        let orientation = self.initial_orientation(Some(front), Some(Direction::Up));
        self.update_neighbors_oriented(pos, block, orientation);
        self.update_neighbors_oriented(front.relative(pos), block, orientation);
    }
}

fn offset(pos: Pos, direction: Direction, distance: i32) -> Pos {
    let [dx, dy, dz] = direction.offset();
    [
        pos[0] + dx * distance,
        pos[1] + dy * distance,
        pos[2] + dz * distance,
    ]
}
