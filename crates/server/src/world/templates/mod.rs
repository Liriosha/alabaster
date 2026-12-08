mod capture;
mod manager;
mod nbt;
mod paths;
mod placing;

use calcite_data::Block;
use calcite_nbt::Compound;

use super::Level;
use super::blocks::Pos;

pub use calcite_worldgen::template::{TemplateBlock, TemplateEntity};
pub use manager::SharedTemplates;
pub use placing::TemplatePlacement;

pub struct TemplateCapture<'a> {
    pub id: &'a str,
    pub position: Pos,
    pub size: [i32; 3],
    pub author: &'a str,
    pub ignored: &'a [Block],
}

pub enum TemplateEffect {
    Capture { id: String, min: Pos, max: Pos },
    Spawn(Vec<Compound>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StructureTemplate {
    pub size: [i32; 3],
    pub palettes: Vec<Vec<TemplateBlock>>,
    pub entities: Vec<TemplateEntity>,
    pub author: String,
}

impl Level {
    pub fn fill_template(&mut self, capture: &TemplateCapture) -> Option<(Pos, Pos)> {
        let captured =
            self.capture_template_blocks(capture.position, capture.size, capture.ignored);
        let templates = self.templates.clone();
        let mut manager = templates.lock();
        let template = manager.get_or_create(capture.id);
        let bounds = captured.map(|captured| {
            template.size = capture.size;
            template.palettes = vec![captured.blocks];
            template.entities.clear();
            (captured.min, captured.max)
        });
        template.author = capture.author.to_owned();
        bounds
    }
}
