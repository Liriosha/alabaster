use calcite_data::{BedRule, BlockState, Direction, RespawnRole};
use calcite_physics::{CollisionContext, outline_shape};

use super::Level;
use super::blocks::{Pos, UPDATE_ALL, sound_event};
use super::interaction::{facing, is_true, value, with_bool};

const PART: &str = "part";
const HEAD: &str = "head";
const OCCUPIED: &str = "occupied";
const STRAW_BED_BREAK_LEAVE: &str = "minecraft:block.straw_bed.break_leave";

pub fn bed_kind(state: BlockState) -> Option<BedRule> {
    match state.respawn_role() {
        RespawnRole::Bed(kind) => Some(kind),
        _ => None,
    }
}

pub fn is_head(state: BlockState) -> bool {
    value(state, PART) == Some(HEAD)
}

pub fn is_occupied(state: BlockState) -> bool {
    is_true(state, OCCUPIED)
}

pub fn bed_facing(state: BlockState) -> Direction {
    facing(state).expect("beds face a direction")
}

pub fn neighbour_direction(state: BlockState) -> Direction {
    if is_head(state) {
        bed_facing(state).opposite()
    } else {
        bed_facing(state)
    }
}

impl Level {
    pub fn sleep_height(&self, state: BlockState, pos: Pos) -> Option<f64> {
        let (state, pos) = match bed_kind(state)? {
            BedRule::Straw if is_head(state) => {
                let below = neighbour_direction(state).relative(pos);
                let laying_on = self.block(below);
                if laying_on.block() != state.block() || is_head(laying_on) {
                    return None;
                }
                (laying_on, below)
            }
            _ => (state, pos),
        };
        let shape = outline_shape(state, self, pos, &CollisionContext::empty());
        (!shape.is_empty()).then(|| shape.max(1))
    }

    pub fn set_bed_occupied(&mut self, pos: Pos, occupied: bool) {
        let state = self.block(pos);
        self.set_block(pos, with_bool(state, OCCUPIED, occupied), UPDATE_ALL);
    }

    pub fn remove_bed(&mut self, head: BlockState, pos: Pos) {
        self.remove_block(pos);
        let foot = bed_facing(head).opposite().relative(pos);
        if self.block(foot).block() == head.block() {
            self.remove_block(foot);
        }
    }

    pub fn destroy_straw_bed(&mut self, pos: Pos) {
        self.play_sound(sound_event(STRAW_BED_BREAK_LEAVE), pos, 1.0, 1.0);
        self.set_block(pos, BlockState::AIR, UPDATE_ALL);
    }
}
