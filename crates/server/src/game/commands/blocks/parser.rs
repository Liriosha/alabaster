use calcite_brigadier::StringReader;
use calcite_data::{Block, BlockState, Property};
use calcite_java::parse_decimal_int;
use calcite_nbt::Compound;

use super::super::arguments::{parse_compound, read_identifier};
use super::super::message::{CommandError, Message, failure_at, string};

pub const BLOCK_REGISTRY: &str = "minecraft:block";
const DEFAULT_ID: &str = "minecraft:";
const START_PROPERTIES: char = '[';
const END_PROPERTIES: char = ']';
const START_NBT: char = '{';
const EQUALS: char = '=';
const SEPARATOR: char = ',';
const TAG: char = '#';

#[derive(Debug, Clone, PartialEq)]
pub struct BlockInput {
    pub state: BlockState,
    pub properties: Vec<Property>,
    pub nbt: Option<Compound>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BlockPredicate {
    Block(BlockInput),
    Tag {
        entries: Vec<u32>,
        properties: Vec<(String, String)>,
        nbt: Option<Compound>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Suggest {
    Nothing,
    BlockIdOrTag,
    Block,
    Tag,
    OpenPropertiesOrNbt,
    OpenVaguePropertiesOrNbt,
    OpenNbt,
    PropertyNameOrEnd,
    VaguePropertyNameOrEnd,
    PropertyName,
    VaguePropertyName,
    Equals,
    PropertyValue(Property),
    VaguePropertyValue(String),
    NextPropertyOrEnd,
}

pub struct BlockStateParser<'r, 'a> {
    reader: &'r mut StringReader<'a>,
    for_testing: bool,
    id: String,
    pub(super) state: Option<BlockState>,
    pub(super) properties: Vec<Property>,
    pub(super) vague: Vec<(String, String)>,
    pub(super) tag: Option<Vec<u32>>,
    nbt: Option<Compound>,
    pub(super) suggestions: Suggest,
}

pub fn parse_block_input(reader: &mut StringReader) -> Result<BlockInput, CommandError> {
    let mut parser = BlockStateParser::new(reader, false);
    parser.parse()?;
    Ok(parser.into_input())
}

pub fn parse_block_predicate(reader: &mut StringReader) -> Result<BlockPredicate, CommandError> {
    let mut parser = BlockStateParser::new(reader, true);
    parser.parse()?;
    Ok(match parser.tag {
        Some(tag) => BlockPredicate::Tag {
            entries: tag,
            properties: parser.vague,
            nbt: parser.nbt,
        },
        None => BlockPredicate::Block(parser.into_input()),
    })
}

pub fn block_tag(name: &str) -> Option<Vec<u32>> {
    calcite_data::tags()
        .get(BLOCK_REGISTRY, name)
        .map(<[u32]>::to_vec)
}

pub fn tag_blocks(tag: &[u32]) -> impl Iterator<Item = Block> + '_ {
    tag.iter()
        .filter_map(|&id| u16::try_from(id).ok().and_then(Block::from_id))
}

pub fn is_integer(property: Property) -> bool {
    property
        .values()
        .iter()
        .all(|value| value.parse::<i32>().is_ok())
}

pub fn property_value(property: Property, raw: &str) -> Option<usize> {
    let values = property.values();
    if is_integer(property) {
        let number = parse_decimal_int(raw)?.to_string();
        return values.iter().position(|value| *value == number);
    }
    values.iter().position(|value| *value == raw)
}

impl<'r, 'a> BlockStateParser<'r, 'a> {
    pub fn new(reader: &'r mut StringReader<'a>, for_testing: bool) -> BlockStateParser<'r, 'a> {
        BlockStateParser {
            reader,
            for_testing,
            id: DEFAULT_ID.to_owned(),
            state: None,
            properties: Vec::new(),
            vague: Vec::new(),
            tag: None,
            nbt: None,
            suggestions: Suggest::Nothing,
        }
    }

    pub fn cursor(&self) -> usize {
        self.reader.cursor()
    }

    fn into_input(self) -> BlockInput {
        BlockInput {
            state: self.state.unwrap_or(BlockState::AIR),
            properties: self.properties,
            nbt: self.nbt,
        }
    }

    pub fn parse(&mut self) -> Result<(), CommandError> {
        self.suggestions = if self.for_testing {
            Suggest::BlockIdOrTag
        } else {
            Suggest::Block
        };
        if self.reader.peek() == Some(TAG) {
            self.read_tag()?;
            self.suggestions = Suggest::OpenVaguePropertiesOrNbt;
            if self.reader.peek() == Some(START_PROPERTIES) {
                self.read_vague_properties()?;
                self.suggestions = Suggest::OpenNbt;
            }
        } else {
            self.read_block()?;
            self.suggestions = Suggest::OpenPropertiesOrNbt;
            if self.reader.peek() == Some(START_PROPERTIES) {
                self.read_properties()?;
                self.suggestions = Suggest::OpenNbt;
            }
        }
        if self.reader.peek() == Some(START_NBT) {
            self.suggestions = Suggest::Nothing;
            self.nbt = Some(parse_compound(self.reader)?);
        }
        Ok(())
    }

    fn read_block(&mut self) -> Result<(), CommandError> {
        let start = self.reader.cursor();
        self.id = read_identifier(self.reader)?;
        let Some(block) = Block::from_name(&self.id) else {
            self.reader.set_cursor(start);
            return Err(failure_at(
                "argument.block.id.invalid",
                vec![string(&self.id)],
                self.reader,
            ));
        };
        self.state = Some(block.default_state());
        Ok(())
    }

    fn read_tag(&mut self) -> Result<(), CommandError> {
        if !self.for_testing {
            return Err(failure_at(
                "argument.block.tag.disallowed",
                Vec::new(),
                self.reader,
            ));
        }
        let start = self.reader.cursor();
        self.reader.expect::<Message>(TAG)?;
        self.suggestions = Suggest::Tag;
        let id = read_identifier(self.reader)?;
        let Some(tag) = block_tag(&id) else {
            self.reader.set_cursor(start);
            return Err(failure_at(
                "arguments.block.tag.unknown",
                vec![string(&id)],
                self.reader,
            ));
        };
        self.tag = Some(tag);
        Ok(())
    }

    fn read_properties(&mut self) -> Result<(), CommandError> {
        let Some(mut state) = self.state else {
            return Ok(());
        };
        self.reader.skip();
        self.suggestions = Suggest::PropertyNameOrEnd;
        self.reader.skip_whitespace();
        while self.reader.can_read() && self.reader.peek() != Some(END_PROPERTIES) {
            self.reader.skip_whitespace();
            let key_start = self.reader.cursor();
            let key = self.reader.read_string::<Message>()?;
            let Some(property) = state.block().property(&key) else {
                self.reader.set_cursor(key_start);
                let arguments = vec![string(&self.id), string(&key)];
                return Err(failure_at(
                    "argument.block.property.unknown",
                    arguments,
                    self.reader,
                ));
            };
            if self.properties.contains(&property) {
                self.reader.set_cursor(key_start);
                let arguments = vec![string(&key), string(&self.id)];
                return Err(failure_at(
                    "argument.block.property.duplicate",
                    arguments,
                    self.reader,
                ));
            }
            self.reader.skip_whitespace();
            self.suggestions = Suggest::Equals;
            if self.reader.peek() != Some(EQUALS) {
                let arguments = vec![string(&key), string(&self.id)];
                return Err(failure_at(
                    "argument.block.property.novalue",
                    arguments,
                    self.reader,
                ));
            }
            self.reader.skip();
            self.reader.skip_whitespace();
            self.suggestions = Suggest::PropertyValue(property);
            let value_start = self.reader.cursor();
            let raw = self.reader.read_string::<Message>()?;
            let Some(value) = property_value(property, &raw) else {
                self.reader.set_cursor(value_start);
                let arguments = vec![string(&self.id), string(&raw), string(property.name())];
                return Err(failure_at(
                    "argument.block.property.invalid",
                    arguments,
                    self.reader,
                ));
            };
            state = state.with(property, value).unwrap_or(state);
            self.state = Some(state);
            self.properties.push(property);
            self.suggestions = Suggest::NextPropertyOrEnd;
            self.reader.skip_whitespace();
            if self.reader.can_read() {
                if self.reader.peek() != Some(SEPARATOR) {
                    if self.reader.peek() != Some(END_PROPERTIES) {
                        return Err(failure_at(
                            "argument.block.property.unclosed",
                            Vec::new(),
                            self.reader,
                        ));
                    }
                    break;
                }
                self.reader.skip();
                self.suggestions = Suggest::PropertyName;
            }
        }
        self.close_properties(None)
    }

    fn read_vague_properties(&mut self) -> Result<(), CommandError> {
        self.reader.skip();
        self.suggestions = Suggest::VaguePropertyNameOrEnd;
        let mut value_start = None;
        self.reader.skip_whitespace();
        while self.reader.can_read() && self.reader.peek() != Some(END_PROPERTIES) {
            self.reader.skip_whitespace();
            let key_start = self.reader.cursor();
            let key = self.reader.read_string::<Message>()?;
            if self.vague.iter().any(|(existing, _)| *existing == key) {
                self.reader.set_cursor(key_start);
                let arguments = vec![string(&key), string(&self.id)];
                return Err(failure_at(
                    "argument.block.property.duplicate",
                    arguments,
                    self.reader,
                ));
            }
            self.reader.skip_whitespace();
            if self.reader.peek() != Some(EQUALS) {
                self.reader.set_cursor(key_start);
                let arguments = vec![string(&key), string(&self.id)];
                return Err(failure_at(
                    "argument.block.property.novalue",
                    arguments,
                    self.reader,
                ));
            }
            self.reader.skip();
            self.reader.skip_whitespace();
            self.suggestions = Suggest::VaguePropertyValue(key.clone());
            value_start = Some(self.reader.cursor());
            let value = self.reader.read_string::<Message>()?;
            self.vague.push((key, value));
            self.reader.skip_whitespace();
            if self.reader.can_read() {
                value_start = None;
                if self.reader.peek() != Some(SEPARATOR) {
                    if self.reader.peek() != Some(END_PROPERTIES) {
                        return Err(failure_at(
                            "argument.block.property.unclosed",
                            Vec::new(),
                            self.reader,
                        ));
                    }
                    break;
                }
                self.reader.skip();
                self.suggestions = Suggest::VaguePropertyName;
            }
        }
        self.close_properties(value_start)
    }

    fn close_properties(&mut self, value_start: Option<usize>) -> Result<(), CommandError> {
        if self.reader.can_read() {
            self.reader.skip();
            return Ok(());
        }
        if let Some(start) = value_start {
            self.reader.set_cursor(start);
        }
        Err(failure_at(
            "argument.block.property.unclosed",
            Vec::new(),
            self.reader,
        ))
    }
}
