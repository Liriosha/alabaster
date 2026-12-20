use super::Level;
use super::block_entities::{Data, Jigsaw};
use super::blocks::Pos;
use super::interaction::orientation_front;

pub struct JigsawStart {
    pub pool: String,
    pub target: String,
    pub position: Pos,
}

impl Level {
    pub fn edit_jigsaw(&mut self, pos: Pos, edit: Jigsaw) -> bool {
        let Some(entity) = self.block_entity_mut(pos) else {
            return false;
        };
        let Data::Jigsaw(jigsaw) = &mut entity.data else {
            return false;
        };
        *jigsaw = edit;
        self.block_entity_changed(pos);
        self.send_block_updated(pos);
        true
    }

    pub fn jigsaw_start(&self, pos: Pos) -> Option<JigsawStart> {
        let entity = self.block_entity(pos)?;
        let Data::Jigsaw(jigsaw) = &entity.data else {
            return None;
        };
        let front = orientation_front(self.block(pos))?;
        Some(JigsawStart {
            pool: jigsaw.pool.clone(),
            target: jigsaw.target.clone(),
            position: front.relative(pos),
        })
    }
}
