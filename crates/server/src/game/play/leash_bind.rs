use crate::outbox::Outbox;
use calcite_protocol::play::UseItemOnRequest;

use super::PlayListener;
use super::block_item::Used;
use super::swing::SwingAnimation;
use crate::game::Shared;
use crate::world::blocks::Pos;

const FENCES: &str = "minecraft:fences";

#[derive(Default)]
pub struct LeashBind {
    pub binds: bool,
    pub discards_knot: bool,
    pub bound: Option<Pos>,
    pub tail: Option<(i32, SwingAnimation)>,
}

impl PlayListener {
    pub(super) fn bind_leashes(
        &mut self,
        pos: Pos,
        bind: &mut LeashBind,
        shared: &mut Shared,
    ) -> Used {
        if !shared.world.levels[self.level].block(pos).is_in_tag(FENCES) {
            return Used::Pass;
        }
        if bind.binds {
            bind.bound = Some(pos);
            return Used::Success { to_self: true };
        }
        if bind.discards_knot {
            shared.next_entity_id();
        }
        Used::Pass
    }

    pub fn finish_leash_bind(
        &mut self,
        request: &UseItemOnRequest,
        tail: (i32, SwingAnimation),
        commands: &Outbox,
        shared: &Shared,
    ) {
        let (hand, animation) = tail;
        self.swing_with(commands, hand, animation, true);
        self.swing_with(commands, hand, animation, true);
        self.resend_used_blocks(request, commands, shared);
    }
}
