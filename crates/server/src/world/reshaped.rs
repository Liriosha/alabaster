use std::collections::HashMap;

use calcite_data::BlockState;
use calcite_physics::BlockEntityShape;

use super::Level;
use super::blocks::Pos;

pub struct Reshaped {
    pub pos: Pos,
    mark: usize,
    game_time: i64,
}

enum Rewrite {
    Block(Pos, BlockState, Option<BlockEntityShape>),
    Sent(Pos),
}

#[derive(Default)]
pub struct Reshaping {
    pending: Vec<Reshaped>,
    rewrites: Vec<Rewrite>,
}

pub struct Rewound {
    blocks: HashMap<Pos, (BlockState, Option<BlockEntityShape>)>,
    pub game_time: i64,
}

impl Rewound {
    pub fn block(&self, pos: Pos) -> Option<BlockState> {
        self.blocks.get(&pos).map(|&(state, _)| state)
    }

    pub fn block_entity_shape(&self, pos: Pos) -> Option<Option<BlockEntityShape>> {
        self.blocks.get(&pos).map(|&(_, shape)| shape)
    }
}

impl Reshaping {
    pub fn pending(&self) -> &[Reshaped] {
        &self.pending
    }

    pub fn rewound(&self, entry: &Reshaped, game_time: i64) -> Option<Rewound> {
        let later = &self.rewrites[entry.mark..];
        let rewritten = later
            .iter()
            .any(|rewrite| matches!(rewrite, Rewrite::Block(..)));
        if !rewritten && entry.game_time == game_time {
            return None;
        }
        let mut blocks = HashMap::new();
        for rewrite in later.iter().rev() {
            if let Rewrite::Block(pos, old, shape) = rewrite {
                blocks.insert(*pos, (*old, *shape));
            }
        }
        Some(Rewound {
            blocks,
            game_time: entry.game_time,
        })
    }

    pub fn sent_after(&self, entry: &Reshaped) -> impl Iterator<Item = Pos> + '_ {
        self.rewrites[entry.mark..]
            .iter()
            .filter_map(|rewrite| match rewrite {
                Rewrite::Sent(pos) => Some(*pos),
                Rewrite::Block(..) => None,
            })
    }
}

impl Level {
    pub fn has_reshaped(&self) -> bool {
        !self.reshaping.pending.is_empty()
    }

    pub fn take_reshaped(&mut self) -> Reshaping {
        std::mem::take(&mut self.reshaping)
    }

    pub(super) fn note_reshaped(&mut self, pos: Pos, old: BlockState, current: BlockState) {
        let old_shape = calcite_physics::block_collision_shape(old, &*self, pos);
        let new_shape = calcite_physics::block_collision_shape(current, &*self, pos);
        if calcite_physics::join_is_not_empty(
            &old_shape,
            &new_shape,
            calcite_physics::BooleanOp::NOT_SAME,
        ) {
            let (mark, game_time) = (self.reshaping.rewrites.len(), self.game_time());
            self.reshaping.pending.push(Reshaped {
                pos,
                mark,
                game_time,
            });
            self.follow_ups.note_reshaped();
        }
    }

    pub(super) fn note_rewritten(&mut self, pos: Pos, old: BlockState) {
        if self.has_reshaped() {
            let shape = self.block_entity_collision(pos);
            self.reshaping
                .rewrites
                .push(Rewrite::Block(pos, old, shape));
        }
    }

    pub(super) fn note_sent(&mut self, pos: Pos) {
        if self.has_reshaped() {
            self.reshaping.rewrites.push(Rewrite::Sent(pos));
        }
    }
}
