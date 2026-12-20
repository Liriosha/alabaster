use std::collections::HashMap;

use calcite_data::Direction;

use super::blocks::Pos;

#[derive(Clone, Copy)]
pub struct FrameSignal {
    pub id: i32,
    pub direction: Direction,
    pub output: i32,
}

#[derive(Default)]
pub struct Frames {
    at: HashMap<Pos, Vec<FrameSignal>>,
    blocks: HashMap<i32, Pos>,
}

impl Frames {
    pub fn show(&mut self, pos: Pos, signal: FrameSignal) {
        self.hide(signal.id);
        self.blocks.insert(signal.id, pos);
        self.at.entry(pos).or_default().push(signal);
    }

    pub fn hide(&mut self, id: i32) {
        let Some(pos) = self.blocks.remove(&id) else {
            return;
        };
        if let Some(signals) = self.at.get_mut(&pos) {
            signals.retain(|signal| signal.id != id);
            if signals.is_empty() {
                self.at.remove(&pos);
            }
        }
    }

    pub fn output_at(&self, pos: Pos, direction: Direction) -> Option<i32> {
        let mut facing = self
            .at
            .get(&pos)?
            .iter()
            .filter(|signal| signal.direction == direction);
        match (facing.next(), facing.next()) {
            (Some(signal), None) => Some(signal.output),
            _ => None,
        }
    }
}
