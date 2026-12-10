use calcite_data::BlockState;
use calcite_java::mth::{atan2, rad_to_deg, wrap_degrees};

use super::Level;
use super::block_entities::sign::{SignText, TextSlot};
use super::block_entities::{Data, Sign, type_name};
use super::blocks::Pos;
use super::interaction::{data_2d, degrees_of_segment, facing, value};

const WALL_SIGNS: &str = "minecraft:wall_signs";
const HANGING_SIGN: &str = "minecraft:hanging_sign";
const ROTATION: &str = "rotation";
const QUARTER_TURN: f32 = 90.0;
const CENTER: f64 = 0.5;
const WALL_SIGN_INSET: f64 = 0.4375;
const SIGN_FAIL: &str = "minecraft:block.sign.waxed_interact_fail";
const HANGING_SIGN_FAIL: &str = "minecraft:block.hanging_sign.waxed_interact_fail";
const EDIT_BUFFER: f64 = 4.0;

pub struct Editor {
    pub uuid: u128,
    pub eye: [f64; 3],
    pub reach: f64,
}

#[derive(Default)]
pub struct Editors(Vec<Editor>);

impl Editors {
    pub fn new(editors: Vec<Editor>) -> Editors {
        Editors(editors)
    }

    fn within_reach(&self, uuid: u128, pos: Pos) -> bool {
        self.0
            .iter()
            .find(|editor| editor.uuid == uuid)
            .is_some_and(|editor| {
                let reach = editor.reach + EDIT_BUFFER;
                let distance: f64 = (0..3)
                    .map(|axis| {
                        let (min, max) = (f64::from(pos[axis]), f64::from(pos[axis]) + 1.0);
                        let outside = (min - editor.eye[axis])
                            .max(editor.eye[axis] - max)
                            .max(0.0);
                        outside * outside
                    })
                    .sum();
                distance < reach * reach
            })
    }
}

impl Level {
    pub fn sign(&self, pos: Pos) -> Option<&Sign> {
        match self.block_entity(pos).map(|entity| &entity.data) {
            Some(Data::Sign(sign)) => Some(sign),
            _ => None,
        }
    }

    pub fn sign_mut(&mut self, pos: Pos) -> Option<&mut Sign> {
        match self.block_entity_mut(pos).map(|entity| &mut entity.data) {
            Some(Data::Sign(sign)) => Some(sign),
            _ => None,
        }
    }

    pub fn update_sign_text(&mut self, pos: Pos, slot: TextSlot, text: SignText) -> bool {
        let Some(sign) = self.sign_mut(pos) else {
            return false;
        };
        if *sign.text(slot) == text {
            return false;
        }
        *sign.text_mut(slot) = text;
        self.sign_updated(pos);
        true
    }

    pub fn wax_sign(&mut self, pos: Pos) -> bool {
        let Some(sign) = self.sign_mut(pos).filter(|sign| !sign.waxed) else {
            return false;
        };
        sign.waxed = true;
        self.sign_updated(pos);
        true
    }

    pub(in crate::world) fn sign_loaded(&mut self, pos: Pos) {
        if self.sign(pos).is_some_and(|sign| sign.unresolved) {
            self.unresolved_signs.push(pos);
            self.follow_ups.note_block_text();
        }
    }

    pub fn sign_updated(&mut self, pos: Pos) {
        self.block_entity_changed(pos);
        self.send_block_updated(pos);
    }

    pub fn sign_fail_sound(&self, pos: Pos) -> &'static str {
        match self.block_entity(pos).map(|entity| type_name(entity.kind)) {
            Some(HANGING_SIGN) => HANGING_SIGN_FAIL,
            _ => SIGN_FAIL,
        }
    }

    pub(in crate::world) fn tick_sign(&mut self, pos: Pos) {
        let Some(editor) = self.sign(pos).and_then(|sign| sign.editor) else {
            return;
        };
        if !self.editors.within_reach(editor, pos)
            && let Some(sign) = self.sign_mut(pos)
        {
            sign.editor = None;
        }
    }
}

pub fn slot_facing(state: BlockState, pos: Pos, position: [f64; 3]) -> TextSlot {
    let wall = state.is_in_tag(WALL_SIGNS);
    let center = match facing(state).filter(|_| wall) {
        Some(facing) => {
            let [step_x, _, step_z] = facing.offset().map(f64::from);
            [
                CENTER - WALL_SIGN_INSET * step_x,
                CENTER - WALL_SIGN_INSET * step_z,
            ]
        }
        None => [CENTER, CENTER],
    };
    let dx = position[0] - (f64::from(pos[0]) + center[0]);
    let dz = position[2] - (f64::from(pos[2]) + center[1]);
    let player = rad_to_deg(atan2(dz, dx)) as f32 - QUARTER_TURN;
    if wrap_degrees(player - sign_degrees(state)).abs() <= QUARTER_TURN {
        TextSlot::Front
    } else {
        TextSlot::Back
    }
}

fn sign_degrees(state: BlockState) -> f32 {
    match value(state, ROTATION).and_then(|rotation| rotation.parse().ok()) {
        Some(segment) => degrees_of_segment(segment),
        None => facing(state).map_or(0.0, |facing| (data_2d(facing) & 3) as f32 * QUARTER_TURN),
    }
}
