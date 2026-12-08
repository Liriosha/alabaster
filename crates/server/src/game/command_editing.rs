use calcite_data::game_rule_ids::COMMAND_BLOCKS_WORK;

use super::Game;
use super::entities::minecart;
use crate::messages::ConnectionId;

impl Game {
    pub(super) fn edit_command_cart(
        &mut self,
        origin: ConnectionId,
        entity: i32,
        command: &str,
        track_output: bool,
    ) {
        let Some((allowed, level)) = self.with_player(origin, |player, _, shared| {
            (
                player.can_use_game_master_blocks(shared),
                player.level_index(),
            )
        }) else {
            return;
        };
        if !allowed {
            self.with_player(origin, |player, commands, _| {
                player.refuse_game_master_edit(commands)
            });
            return;
        }
        let enabled = self.shared.world.rules.boolean(COMMAND_BLOCKS_WORK);
        let Some(cart) = self.entities[level].get_mut(entity) else {
            return;
        };
        if minecart::edit_command(cart, command, track_output, enabled) {
            self.with_player(origin, |player, commands, _| {
                player.confirm_command(commands, command, enabled)
            });
        }
    }
}
