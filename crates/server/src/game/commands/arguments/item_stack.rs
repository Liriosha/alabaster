use calcite_brigadier::{BuiltIn, StringReader, SyntaxError};
use calcite_codec::DataResult;
use calcite_data::registry;
use calcite_items::{
    Context, ItemStack, Patch, component_id, component_name, decode_component, is_persistent,
};
use calcite_nbt::Tag;

use super::super::super::component::{Decoding, decode, encode};
use super::super::exception_text;
use super::super::message::{CommandError, Message, failure, failure_at, string as string_tag};
use super::super::suggestions::{Builder, filter_resources, suggest_resources};
use super::read_identifier;

const ITEMS: &str = "minecraft:item";
const START_COMPONENTS: char = '[';
const END_COMPONENTS: char = ']';
const SEPARATOR: char = ',';
const ASSIGNMENT: char = '=';
const REMOVED: char = '!';

#[derive(Debug, Clone, PartialEq)]
pub struct ItemInput {
    pub item: u32,
    pub patch: Patch,
}

#[derive(Clone, Copy)]
enum Hint {
    Nothing,
    Item,
    StartComponents,
    AssignmentOrRemoval,
    Component,
    Assignment,
    NextOrEnd,
}

pub struct CommandItems {
    decoding: Decoding,
}

impl CommandItems {
    pub fn new() -> CommandItems {
        CommandItems {
            decoding: Decoding::new(),
        }
    }

    pub fn interrupted(&self, reader: &StringReader) -> Option<CommandError> {
        let message = self.decoding.thrown()?;
        Some(SyntaxError::at(
            Message::from(BuiltIn::ParseException { message }),
            reader,
        ))
    }
}

impl Context for CommandItems {
    fn text<'a>(&self, tag: &'a Tag) -> DataResult<'a, Tag> {
        decode(&self.decoding, tag).map(|component| encode(&component))
    }

    fn snbt(&self, text: &str) -> Result<Tag, String> {
        let mut reader = StringReader::new(text);
        let parsed =
            calcite_snbt::parse::<Message>(&mut reader).map_err(|error| exception_text(&error))?;
        reader.skip_whitespace();
        if reader.can_read() {
            return Err(exception_text(&failure_at(
                "argument.nbt.trailing",
                Vec::new(),
                &reader,
            )));
        }
        Ok(parsed)
    }
}

struct ItemParser<'r, 's> {
    reader: &'r mut StringReader<'s>,
    hint: Hint,
    item: u32,
    patch: Patch,
    seen: Vec<u16>,
    items: CommandItems,
}

impl<'r, 's> ItemParser<'r, 's> {
    fn new(reader: &'r mut StringReader<'s>) -> ItemParser<'r, 's> {
        ItemParser {
            reader,
            hint: Hint::Nothing,
            item: 0,
            patch: Patch::default(),
            seen: Vec::new(),
            items: CommandItems::new(),
        }
    }

    fn parse(&mut self) -> Result<(), CommandError> {
        self.hint = Hint::Item;
        self.read_item()?;
        self.hint = Hint::StartComponents;
        if self.reader.peek() == Some(START_COMPONENTS) {
            self.hint = Hint::Nothing;
            self.read_components()?;
        }
        Ok(())
    }

    fn read_item(&mut self) -> Result<(), CommandError> {
        let start = self.reader.cursor();
        let id = read_identifier(self.reader)?;
        match registry(ITEMS).and_then(|items| items.id_of(&id)) {
            Some(item) => {
                self.item = item as u32;
                Ok(())
            }
            None => {
                self.reader.set_cursor(start);
                Err(failure_at(
                    "argument.item.id.invalid",
                    vec![string_tag(&id)],
                    self.reader,
                ))
            }
        }
    }

    fn read_components(&mut self) -> Result<(), CommandError> {
        self.reader.expect::<Message>(START_COMPONENTS)?;
        self.hint = Hint::AssignmentOrRemoval;
        while self
            .reader
            .peek()
            .is_some_and(|next| next != END_COMPONENTS)
        {
            self.reader.skip_whitespace();
            if self.reader.peek() == Some(REMOVED) {
                self.reader.skip();
                self.hint = Hint::Component;
                let component = self.read_new_component_type()?;
                self.patch.0.push((component, None));
                self.hint = Hint::Nothing;
                self.reader.skip_whitespace();
            } else {
                let component = self.read_new_component_type()?;
                self.hint = Hint::Assignment;
                self.reader.skip_whitespace();
                self.reader.expect::<Message>(ASSIGNMENT)?;
                self.hint = Hint::Nothing;
                self.reader.skip_whitespace();
                let value = self.read_component(component)?;
                self.patch.0.push((component, Some(value)));
                self.reader.skip_whitespace();
            }
            self.hint = Hint::NextOrEnd;
            if self.reader.peek() != Some(SEPARATOR) {
                break;
            }
            self.reader.skip();
            self.reader.skip_whitespace();
            self.hint = Hint::AssignmentOrRemoval;
            if !self.reader.can_read() {
                return Err(failure_at(
                    "arguments.item.component.expected",
                    Vec::new(),
                    self.reader,
                ));
            }
        }
        self.reader.expect::<Message>(END_COMPONENTS)?;
        self.hint = Hint::Nothing;
        Ok(())
    }

    fn read_new_component_type(&mut self) -> Result<u16, CommandError> {
        let component = self.read_component_type()?;
        if self.seen.contains(&component) {
            return Err(repeated(component));
        }
        self.seen.push(component);
        Ok(component)
    }

    fn read_component_type(&mut self) -> Result<u16, CommandError> {
        if !self.reader.can_read() {
            return Err(failure_at(
                "arguments.item.component.expected",
                Vec::new(),
                self.reader,
            ));
        }
        let start = self.reader.cursor();
        let id = read_identifier(self.reader)?;
        match component_id(&id).filter(|component| is_persistent(*component)) {
            Some(component) => Ok(component),
            None => {
                self.reader.set_cursor(start);
                Err(failure_at(
                    "arguments.item.component.unknown",
                    vec![string_tag(&id)],
                    self.reader,
                ))
            }
        }
    }

    fn read_component(&mut self, component: u16) -> Result<calcite_items::Value, CommandError> {
        let start = self.reader.cursor();
        let tag = calcite_snbt::parse::<Message>(self.reader)?;
        let decoded = decode_component(&self.items, component, &tag).detach();
        if let Some(error) = self.items.interrupted(self.reader) {
            return Err(error);
        }
        match decoded {
            DataResult::Success(value) => Ok(value),
            DataResult::Error(message, _) => {
                self.reader.set_cursor(start);
                Err(failure_at(
                    "arguments.item.component.malformed",
                    vec![
                        string_tag(component_name(component)),
                        string_tag(&message.render()),
                    ],
                    self.reader,
                ))
            }
        }
    }
}

fn repeated(component: u16) -> CommandError {
    failure(
        "arguments.item.component.repeated",
        vec![string_tag(component_name(component))],
    )
}

pub fn parse_item(reader: &mut StringReader) -> Result<ItemInput, CommandError> {
    let start = reader.cursor();
    let mut parser = ItemParser::new(reader);
    if let Err(error) = parser.parse() {
        parser.reader.set_cursor(start);
        return Err(error);
    }
    Ok(ItemInput {
        item: parser.item,
        patch: parser.patch,
    })
}

pub fn suggest_item(builder: Builder) -> calcite_brigadier::Suggestions<Message> {
    let mut reader = StringReader::new(builder.input());
    reader.set_cursor(builder.start());
    let mut parser = ItemParser::new(&mut reader);
    let _ = parser.parse();
    let hint = parser.hint;
    let mut builder = builder.create_offset(reader.cursor());
    match hint {
        Hint::Nothing => {}
        Hint::Item => {
            let items = registry(ITEMS).map_or(&[][..], |items| items.entries);
            suggest_resources(items.iter().copied(), &mut builder, "");
        }
        Hint::StartComponents => suggest_when_empty(&mut builder, &[START_COMPONENTS]),
        Hint::AssignmentOrRemoval => {
            builder.suggest(&REMOVED.to_string());
            suggest_components(&mut builder, "=");
        }
        Hint::Component => suggest_components(&mut builder, ""),
        Hint::Assignment => suggest_when_empty(&mut builder, &[ASSIGNMENT]),
        Hint::NextOrEnd => suggest_when_empty(&mut builder, &[SEPARATOR, END_COMPONENTS]),
    }
    builder.build()
}

fn suggest_when_empty(builder: &mut Builder, symbols: &[char]) {
    if builder.remaining().is_empty() {
        for symbol in symbols {
            builder.suggest(&symbol.to_string());
        }
    }
}

fn suggest_components(builder: &mut Builder, suffix: &str) {
    let contents = builder.remaining_lower().to_owned();
    let mut accepted = Vec::new();
    filter_resources(
        calcite_items::persistent_components(),
        &contents,
        &mut |id: &str| {
            accepted.push(format!("{id}{suffix}"));
        },
    );
    for suggestion in accepted {
        builder.suggest(&suggestion);
    }
}

pub fn create_stack(input: &ItemInput, count: i32) -> Result<ItemStack, CommandError> {
    let stack = ItemStack::new(input.item, count, input.patch.clone());
    let max = stack.max_stack_size();
    if count > max {
        let name = registry(ITEMS)
            .and_then(|items| items.name_of(input.item as usize))
            .unwrap_or_default();
        return Err(failure(
            "arguments.item.overstacked",
            vec![string_tag(name), Tag::Int(max)],
        ));
    }
    stack
        .validate_strict()
        .map_err(|message| failure("arguments.item.malformed", vec![string_tag(&message)]))?;
    Ok(stack)
}
