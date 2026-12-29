use crate::outbox::Outbox;
use std::rc::Rc;

use calcite_items::{ItemStack, Patch};
use calcite_protocol::play::UseItemOnRequest;

use super::commands::CommandSource;
use super::play::{MAIN_HAND, PlayListener, Scores, SignStep, Used};
use super::scoreboard::Packets;
use super::{Game, Listener, Shared};
use crate::messages::ConnectionId;
use crate::world::block_entities::sign::SignText;
use crate::world::blocks::Pos;
use crate::world::interaction::block_center;
use crate::world::signs::Editors;

impl Game {
    pub(super) fn use_sign(&mut self, id: ConnectionId, request: &UseItemOnRequest, now: u64) {
        let Some(level) = self.player(id).map(PlayListener::level_index) else {
            return;
        };
        let pos = request.hit.pos;
        let mut others = Packets::new();
        let stepped = self.with_scored_player(id, &mut others, |player, commands, shared, _| {
            let held = Some(player.held_in(request.hand)).filter(|stack| !stack.is_empty());
            (player.use_item_on_sign(request, commands, shared), held)
        });
        let Some((step, held)) = stepped else {
            return;
        };
        self.flush_signals(id);
        self.broadcast_from(id, &others);
        let used = match step {
            SignStep::Applied(applied) => {
                self.run_sign_commands(id, level, pos, &applied.commands);
                let used_stack = held
                    .clone()
                    .unwrap_or_else(|| ItemStack::new(0, 0, Patch::default()));
                self.with_scored_player(id, &mut others, |player, commands, shared, scores| {
                    player.finish_sign_applicator(
                        request,
                        &applied,
                        &used_stack,
                        commands,
                        shared,
                        scores,
                    )
                })
            }
            SignStep::TryEmptyHand if request.hand == MAIN_HAND => {
                let click =
                    self.with_scored_player(id, &mut others, |player, commands, shared, _| {
                        player.click_sign(pos, commands, shared)
                    });
                match click.flatten() {
                    Some(click) => {
                        self.flush_signals(id);
                        self.run_sign_commands(id, level, pos, &click.commands);
                        self.with_scored_player(
                            id,
                            &mut others,
                            |player, commands, shared, scores| {
                                player.finish_sign_click(pos, &click, commands, shared, scores)
                            },
                        )
                    }
                    None => Some(Used::Pass),
                }
            }
            SignStep::TryEmptyHand | SignStep::Pass => Some(Used::Pass),
        };
        self.flush_signals(id);
        self.broadcast_from(id, &others);
        if let Some(used) = used {
            self.continue_use_item_on(id, request, now, used, held);
        }
    }

    fn run_sign_commands(&mut self, id: ConnectionId, level: usize, pos: Pos, commands: &[String]) {
        for command in commands {
            let Some(player) = self.player(id) else {
                return;
            };
            let eye_height = player.eye_height(&self.shared);
            let source = CommandSource::sign(level, block_center(pos), Some((id, eye_height)));
            self.perform_prefixed_command(Rc::new(source), command);
        }
    }

    pub(super) fn with_scored_player<R>(
        &mut self,
        id: ConnectionId,
        others: &mut Packets,
        act: impl FnOnce(&mut PlayListener, &Outbox, &mut Shared, &mut Scores) -> R,
    ) -> Option<R> {
        let peer = self.peers.get_mut(&id)?;
        let Listener::Play(player) = &mut peer.listener else {
            return None;
        };
        let mut scores = Scores {
            board: &mut self.scoreboard,
            to_others: others,
        };
        Some(act(player, &peer.commands, &mut self.shared, &mut scores))
    }

    pub(in crate::game) fn resolve_signs(&mut self) {
        for level in 0..self.shared.world.levels.len() {
            if self.shared.world.levels[level].unresolved_signs.is_empty() {
                continue;
            }
            for pos in std::mem::take(&mut self.shared.world.levels[level].unresolved_signs) {
                self.resolve_sign(level, pos);
            }
        }
    }

    fn resolve_sign(&mut self, level: usize, pos: Pos) {
        let Some(sign) = self.shared.world.levels[level]
            .sign(pos)
            .filter(|sign| sign.unresolved)
            .cloned()
        else {
            return;
        };
        let source = CommandSource::sign(level, block_center(pos), None);
        let front = self.resolve_sign_text(&source, &sign.front);
        let back = self.resolve_sign_text(&source, &sign.back);
        if let Some(sign) = self.shared.world.levels[level].sign_mut(pos) {
            sign.front = front;
            sign.back = back;
            sign.unresolved = false;
        }
    }

    fn resolve_sign_text(&mut self, source: &CommandSource, text: &SignText) -> SignText {
        let mut messages = Vec::with_capacity(text.messages.len());
        let mut filtered = Vec::with_capacity(text.messages.len());
        for line in &text.messages {
            messages.push(
                self.resolve_component(source, line)
                    .unwrap_or_else(|_| line.clone()),
            );
            filtered.push(
                self.resolve_component(source, line)
                    .unwrap_or_else(|_| line.clone()),
            );
        }
        SignText {
            messages,
            filtered,
            ..text.clone()
        }
    }

    pub(super) fn census_sign_editors(&mut self, level: usize) {
        let editors = self
            .in_game()
            .filter(|(_, player)| player.level_index() == level)
            .map(|(_, player)| player.sign_editor(&self.shared))
            .collect();
        self.shared.world.levels[level].editors = Editors::new(editors);
    }
}
