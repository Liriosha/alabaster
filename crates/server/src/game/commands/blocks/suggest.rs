use calcite_brigadier::{StringReader, Suggestions};
use calcite_data::{Block, Property};

use super::super::message::Message;
use super::super::suggestions::{Builder, suggest_resources};
use super::parser::{BLOCK_REGISTRY, BlockStateParser, Suggest, is_integer, tag_blocks};

const OPEN_PROPERTIES: &str = "[";
const CLOSE_PROPERTIES: &str = "]";
const OPEN_NBT: &str = "{";
const EQUALS: &str = "=";
const SEPARATOR: &str = ",";

pub fn suggest_block(builder: Builder, for_testing: bool) -> Suggestions<Message> {
    let mut reader = StringReader::new(builder.input());
    reader.set_cursor(builder.start());
    let mut parser = BlockStateParser::new(&mut reader, for_testing);
    let _ = parser.parse();
    let mut offset = builder.create_offset(parser.cursor());
    parser.suggest(&mut offset);
    offset.build()
}

fn all_blocks() -> impl Iterator<Item = Block> {
    (0..=u16::MAX).map_while(Block::from_id)
}

fn suggest_values(builder: &mut Builder, property: Property) {
    for value in property.values() {
        match value.parse::<i32>() {
            Ok(number) if is_integer(property) => builder.suggest_integer(number),
            _ => builder.suggest(value),
        }
    }
}

impl BlockStateParser<'_, '_> {
    fn suggest(&self, builder: &mut Builder) {
        let empty = builder.remaining().is_empty();
        match &self.suggestions {
            Suggest::Nothing => {}
            Suggest::BlockIdOrTag => {
                self.suggest_tags(builder);
                self.suggest_blocks(builder);
            }
            Suggest::Block => self.suggest_blocks(builder),
            Suggest::Tag => self.suggest_tags(builder),
            Suggest::OpenPropertiesOrNbt => {
                if let (true, Some(state)) = (empty, self.state) {
                    if state.block().properties().next().is_some() {
                        builder.suggest(OPEN_PROPERTIES);
                    }
                    if state.has_block_entity() {
                        builder.suggest(OPEN_NBT);
                    }
                }
            }
            Suggest::OpenVaguePropertiesOrNbt => {
                if let (true, Some(tag)) = (empty, &self.tag) {
                    if tag_blocks(tag).any(|block| block.properties().next().is_some()) {
                        builder.suggest(OPEN_PROPERTIES);
                    }
                    if tag_blocks(tag).any(|block| block.default_state().has_block_entity()) {
                        builder.suggest(OPEN_NBT);
                    }
                }
            }
            Suggest::OpenNbt => {
                if empty && self.has_block_entity() {
                    builder.suggest(OPEN_NBT);
                }
            }
            Suggest::PropertyNameOrEnd => {
                if empty {
                    builder.suggest(CLOSE_PROPERTIES);
                }
                self.suggest_property_names(builder);
            }
            Suggest::VaguePropertyNameOrEnd => {
                if empty {
                    builder.suggest(CLOSE_PROPERTIES);
                }
                self.suggest_vague_property_names(builder);
            }
            Suggest::PropertyName => self.suggest_property_names(builder),
            Suggest::VaguePropertyName => self.suggest_vague_property_names(builder),
            Suggest::Equals => {
                if empty {
                    builder.suggest(EQUALS);
                }
            }
            Suggest::PropertyValue(property) => suggest_values(builder, *property),
            Suggest::VaguePropertyValue(key) => self.suggest_vague_values(builder, key),
            Suggest::NextPropertyOrEnd => {
                if empty {
                    builder.suggest(CLOSE_PROPERTIES);
                }
                let total = self
                    .state
                    .map_or(0, |state| state.block().properties().count());
                if empty && self.properties.len() < total {
                    builder.suggest(SEPARATOR);
                }
            }
        }
    }

    fn suggest_blocks(&self, builder: &mut Builder) {
        suggest_resources(all_blocks().map(Block::name), builder, "");
    }

    fn suggest_tags(&self, builder: &mut Builder) {
        suggest_resources(calcite_data::tags().names(BLOCK_REGISTRY), builder, "#");
    }

    fn has_block_entity(&self) -> bool {
        match (self.state, &self.tag) {
            (Some(state), _) => state.has_block_entity(),
            (None, Some(tag)) => {
                tag_blocks(tag).any(|block| block.default_state().has_block_entity())
            }
            (None, None) => false,
        }
    }

    fn suggest_property_names(&self, builder: &mut Builder) {
        let Some(state) = self.state else {
            return;
        };
        let prefix = builder.remaining_lower().to_owned();
        for property in state.block().properties() {
            if !self.properties.contains(&property) && property.name().starts_with(&prefix) {
                builder.suggest(&format!("{}{EQUALS}", property.name()));
            }
        }
    }

    fn suggest_vague_property_names(&self, builder: &mut Builder) {
        let Some(tag) = &self.tag else {
            return;
        };
        let prefix = builder.remaining_lower().to_owned();
        for property in tag_blocks(tag).flat_map(Block::properties) {
            if !self.has_vague(property.name()) && property.name().starts_with(&prefix) {
                builder.suggest(&format!("{}{EQUALS}", property.name()));
            }
        }
    }

    fn suggest_vague_values(&self, builder: &mut Builder, key: &str) {
        let mut more_properties = false;
        if let Some(tag) = &self.tag {
            for block in tag_blocks(tag) {
                if let Some(property) = block.property(key) {
                    suggest_values(builder, property);
                }
                more_properties = more_properties
                    || block
                        .properties()
                        .any(|property| !self.has_vague(property.name()));
            }
        }
        if more_properties {
            builder.suggest(SEPARATOR);
        }
        builder.suggest(CLOSE_PROPERTIES);
    }

    fn has_vague(&self, name: &str) -> bool {
        self.vague.iter().any(|(key, _)| key == name)
    }
}
