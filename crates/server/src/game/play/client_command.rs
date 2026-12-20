use crate::outbox::Outbox;
use calcite_data::{game_rules, identifier};
use calcite_protocol::play;

use super::{GAME_MASTER_LEVEL, PlayListener};
use crate::game::{Shared, send};
use crate::log;

impl PlayListener {
    pub(super) fn send_stats(&mut self, commands: &Outbox) {
        send(commands, self.stats.award_packet());
    }

    pub(super) fn send_game_rule_values(&self, commands: &Outbox, shared: &Shared) {
        if shared.players.op_level(self.profile.id) < GAME_MASTER_LEVEL {
            log::warn(&format!(
                "Player {} tried to request game rule values without required permissions",
                self.profile.name
            ));
            return;
        }
        let values: Vec<(String, String)> = game_rules()
            .iter()
            .enumerate()
            .filter_map(|(id, rule)| {
                Some((
                    identifier::parse(rule.name)?,
                    shared.world.rules.get(id)?.serialize(),
                ))
            })
            .collect();
        send(commands, play::game_rule_values(&values));
    }
}
