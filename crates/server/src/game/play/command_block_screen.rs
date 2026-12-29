use crate::outbox::Outbox;
use calcite_data::game_rule_ids::COMMAND_BLOCKS_WORK;
use calcite_nbt::Tag;
use calcite_protocol::play::{self, CommandBlockEdit, pack_position};

use super::PlayListener;
use super::block_item::Used;
use crate::game::text::Text;
use crate::game::{Shared, send};
use crate::world::CommandEdit;
use crate::world::blocks::Pos;

const NOT_ALLOWED: &str = "advMode.notAllowed";
const SET_COMMAND: &str = "advMode.setCommand.success";
const SET_DISABLED_COMMAND: &str = "advMode.setCommand.disabled";

impl PlayListener {
    pub(super) fn open_command_block(
        &mut self,
        pos: Pos,
        commands: &Outbox,
        shared: &Shared,
    ) -> Option<Used> {
        let entity = shared.world.levels[self.level].block_entity(pos)?;
        if !self.can_use_game_master_blocks(shared) {
            return None;
        }
        send(
            commands,
            play::block_entity_data(
                pack_position(pos),
                i32::from(entity.kind),
                &entity.save_custom_only().into_java_order(),
            ),
        );
        Some(Used::Success { to_self: false })
    }

    pub(super) fn edit_command_block(
        &mut self,
        edit: CommandBlockEdit,
        commands: &Outbox,
        shared: &mut Shared,
    ) {
        if !self.can_use_game_master_blocks(shared) {
            self.tell(commands, Text::translatable(NOT_ALLOWED, Vec::new()));
            return;
        }
        let enabled = shared.world.rules.boolean(COMMAND_BLOCKS_WORK);
        let command = edit.command.clone();
        let changed = CommandEdit {
            command: edit.command,
            mode: edit.mode,
            track_output: edit.track_output,
            conditional: edit.conditional,
            automatic: edit.automatic,
        };
        if shared.world.levels[self.level].edit_command_block(edit.pos, changed, enabled) {
            self.confirm_command(commands, &command, enabled);
        }
    }

    pub(in crate::game) fn refuse_game_master_edit(&self, commands: &Outbox) {
        self.tell(commands, Text::translatable(NOT_ALLOWED, Vec::new()));
    }

    pub(in crate::game) fn confirm_command(&self, commands: &Outbox, command: &str, enabled: bool) {
        if command.is_empty() {
            return;
        }
        let key = if enabled {
            SET_COMMAND
        } else {
            SET_DISABLED_COMMAND
        };
        self.tell(
            commands,
            Text::translatable(key, vec![Tag::String(command.to_owned())]),
        );
    }

    pub(in crate::game) fn tell(&self, commands: &Outbox, text: Text) {
        if self.accepts_system_chat() {
            let _ =
                commands.send(crate::game::SystemChat::new(&text.into_tag(), false).command(true));
        }
    }
}
