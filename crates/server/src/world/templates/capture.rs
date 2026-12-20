use calcite_data::Block;
use calcite_nbt::Tag;
use calcite_worldgen::template::ordered;

use super::super::Level;
use super::super::block_entities::type_name;
use super::super::blocks::Pos;
use super::TemplateBlock;

pub struct Captured {
    pub min: Pos,
    pub max: Pos,
    pub blocks: Vec<TemplateBlock>,
}

impl Level {
    pub fn capture_template_blocks(
        &self,
        position: Pos,
        size: [i32; 3],
        ignored: &[Block],
    ) -> Option<Captured> {
        if size.iter().any(|&extent| extent < 1) {
            return None;
        }
        let corner = [0, 1, 2].map(|axis| position[axis] + size[axis] - 1);
        let min = [0, 1, 2].map(|axis| position[axis].min(corner[axis]));
        let max = [0, 1, 2].map(|axis| position[axis].max(corner[axis]));
        let mut blocks = Vec::new();
        for z in min[2]..=max[2] {
            for y in min[1]..=max[1] {
                for x in min[0]..=max[0] {
                    let state = self.block([x, y, z]);
                    if ignored.contains(&state.block()) {
                        continue;
                    }
                    let nbt = self.block_entity([x, y, z]).map(|entity| {
                        let mut tag = entity.save_without_metadata();
                        tag.insert(
                            "id".to_owned(),
                            Tag::String(type_name(entity.kind).to_owned()),
                        );
                        tag.into_java_order()
                    });
                    blocks.push(TemplateBlock {
                        pos: [x - min[0], y - min[1], z - min[2]],
                        state,
                        nbt,
                    });
                }
            }
        }
        Some(Captured {
            min,
            max,
            blocks: ordered(blocks),
        })
    }
}
