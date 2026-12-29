use calcite_data::identifier;
use calcite_nbt::Tag;
use calcite_protocol::play::StructureBlockEdit;

use super::Game;
use super::text::Text;
use crate::messages::ConnectionId;
use crate::world::block_entities::{MIRRORS, MODES, ROTATIONS};
use crate::world::blocks::Pos;
use crate::world::templates::TemplateCapture;

const SAVE_AREA: i32 = 1;
const LOAD_AREA: i32 = 2;
const SCAN_AREA: i32 = 3;
const SAVE: &str = "SAVE";
const LOAD: &str = "LOAD";

impl Game {
    pub(super) fn edit_structure_block(&mut self, origin: ConnectionId, edit: &StructureBlockEdit) {
        let Some((allowed, level)) = self.with_player(origin, |player, _, shared| {
            (
                player.can_use_game_master_blocks(shared),
                player.level_index(),
            )
        }) else {
            return;
        };
        let pos = edit.pos;
        if !allowed
            || self.shared.world.levels[level]
                .structure_block(pos)
                .is_none()
        {
            return;
        }
        self.apply_structure_edit(level, edit);
        let named = self.shared.world.levels[level]
            .structure_block(pos)
            .and_then(|structure| structure.name.clone());
        let message = match named {
            Some(name) => self
                .run_structure_update(level, pos, edit.update)
                .map(|key| structure_message(key, &name)),
            None => Some(Text::translatable(
                "structure_block.invalid_structure_name",
                vec![Tag::String(edit.name.clone())],
            )),
        };
        if let Some(message) = message {
            self.with_player(origin, |player, commands, _| player.tell(commands, message));
        }
        let lev = &mut self.shared.world.levels[level];
        lev.block_entity_changed(pos);
        lev.send_block_updated(pos);
        self.send_level_events(level);
    }

    fn apply_structure_edit(&mut self, level: usize, edit: &StructureBlockEdit) {
        let lev = &mut self.shared.world.levels[level];
        lev.set_structure_mode(edit.pos, MODES[edit.mode as usize]);
        let Some(structure) = lev.structure_block_mut(edit.pos) else {
            return;
        };
        structure.name = if edit.name.is_empty() {
            None
        } else {
            identifier::parse(&edit.name)
        };
        structure.offset = edit.offset;
        structure.size = edit.size;
        structure.mirror = MIRRORS[edit.mirror as usize];
        structure.rotation = ROTATIONS[edit.rotation as usize];
        structure.metadata = edit.data.clone();
        structure.ignore_entities = edit.ignore_entities;
        structure.strict = edit.strict;
        structure.show_air = edit.show_air;
        structure.show_bounding_box = edit.show_bounding_box;
        structure.integrity = edit.integrity;
        structure.seed = edit.seed;
    }

    fn run_structure_update(
        &mut self,
        level: usize,
        pos: Pos,
        update: i32,
    ) -> Option<&'static str> {
        match update {
            SAVE_AREA => Some(if self.save_structure_block(level, pos) {
                "structure_block.save_success"
            } else {
                "structure_block.save_failure"
            }),
            LOAD_AREA if !self.structure_loadable(level, pos) => {
                Some("structure_block.load_not_found")
            }
            LOAD_AREA if self.place_structure_if_same_size(level, pos) => {
                Some("structure_block.load_success")
            }
            LOAD_AREA => Some("structure_block.load_prepare"),
            SCAN_AREA if self.shared.world.levels[level].detect_structure_size(pos) => {
                Some("structure_block.size_success")
            }
            SCAN_AREA => Some("structure_block.size_failure"),
            _ => None,
        }
    }

    fn save_structure_block(&mut self, level: usize, pos: Pos) -> bool {
        let Some(structure) = self.shared.world.levels[level]
            .structure_block(pos)
            .filter(|structure| structure.mode == SAVE)
        else {
            return false;
        };
        let Some(id) = structure.name.clone() else {
            return false;
        };
        let position = [0, 1, 2].map(|axis| pos[axis] + structure.offset[axis]);
        let (size, include_entities, author) = (
            structure.size,
            !structure.ignore_entities,
            structure.author.clone(),
        );
        let ignored = [crate::world::structure_block::structure_void()];
        let capture = TemplateCapture {
            id: &id,
            position,
            size,
            author: &author,
            ignored: &ignored,
        };
        self.fill_template(level, &capture, include_entities);
        self.shared.world.templates.lock().save(&id)
    }

    fn structure_loadable(&mut self, level: usize, pos: Pos) -> bool {
        let Some(id) = self.shared.world.levels[level]
            .structure_block(pos)
            .filter(|structure| structure.mode == LOAD)
            .and_then(|structure| structure.name.clone())
        else {
            return false;
        };
        self.shared.world.templates.lock().get(&id).is_some()
    }

    fn place_structure_if_same_size(&mut self, level: usize, pos: Pos) -> bool {
        let lev = &mut self.shared.world.levels[level];
        let Some((id, size)) = lev
            .structure_block(pos)
            .and_then(|structure| Some((structure.name.clone()?, structure.size)))
        else {
            return false;
        };
        let template_size = lev.templates.lock().get(&id).map(|template| template.size);
        if template_size != Some(size) {
            lev.load_structure_info(pos);
            return false;
        }
        let Some((id, position, mut placement, mut random)) = lev.structure_placement(pos) else {
            return true;
        };
        self.place_template(level, &id, position, &mut placement, &mut random);
        true
    }
}

fn structure_message(key: &'static str, name: &str) -> Text {
    let args = if key == "structure_block.size_failure" {
        Vec::new()
    } else {
        vec![Tag::String(name.to_owned())]
    };
    Text::translatable(key, args)
}
