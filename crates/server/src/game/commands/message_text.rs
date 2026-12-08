use std::rc::Rc;

use calcite_brigadier::StringReader;
use calcite_java::character::utf16_len;
use calcite_nbt::Tag;

use super::super::Game;
use super::super::chat::PlayerChatMessage;
use super::super::filtering::Chained;
use super::super::text::Text;
use super::arguments::message;
use super::list::format_list;
use super::message::{CommandError, failure, translation_key};
use super::selector::{EntitySelector, SelectorParser};
use super::source::{CommandSource, Origin, SELECTOR_LEVEL};
use super::{Ctx, Delivery};

const MAX_LENGTH: usize = 256;
const SKIPPED_ERRORS: [&str; 2] = [
    "argument.entity.selector.missing",
    "argument.entity.selector.unknown",
];

#[derive(Debug, Clone, PartialEq)]
pub struct MessageText {
    pub text: String,
    parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq)]
struct Part {
    start: usize,
    end: usize,
    selector: EntitySelector,
}

impl MessageText {
    pub fn parse(
        reader: &mut StringReader,
        allow_selectors: bool,
    ) -> Result<MessageText, CommandError> {
        let length = utf16_len(reader.remaining());
        if length > MAX_LENGTH {
            return Err(failure(
                "argument.message.too_long",
                vec![Tag::Int(length as i32), Tag::Int(MAX_LENGTH as i32)],
            ));
        }
        let text = reader.remaining().to_owned();
        if !allow_selectors {
            reader.set_cursor(reader.total_length());
            return Ok(MessageText {
                text,
                parts: Vec::new(),
            });
        }
        let offset = reader.cursor();
        let mut parts = Vec::new();
        while reader.can_read() {
            if reader.peek() != Some('@') {
                reader.skip();
                continue;
            }
            let start = reader.cursor();
            match SelectorParser::new(reader, true).parse() {
                Ok(selector) => parts.push(Part {
                    start: start - offset,
                    end: reader.cursor() - offset,
                    selector,
                }),
                Err(error)
                    if translation_key(&error).is_some_and(|key| SKIPPED_ERRORS.contains(&key)) =>
                {
                    reader.set_cursor(start + 1);
                }
                Err(error) => return Err(error),
            }
        }
        Ok(MessageText { text, parts })
    }
}

impl Game {
    pub(in crate::game) fn resolve_chat_message(
        &mut self,
        context: &Ctx,
        name: &str,
        delivery: Delivery,
    ) -> Result<(), CommandError> {
        let text = message(context, name);
        let source = &context.source;
        let formatted = self.resolve_message(text, source)?;
        let Some(signed) = source.signed_argument(name) else {
            let message =
                PlayerChatMessage::system(text.text.clone()).with_unsigned_content(formatted);
            self.deliver_chat(source, &message, &delivery);
            return Ok(());
        };
        let message = signed.clone().with_unsigned_content(formatted);
        let Origin::Player(chain) = source.origin else {
            self.deliver_chat(source, &message, &delivery);
            return Ok(());
        };
        let own = self
            .source_player(source)
            .and_then(|id| self.player(id))
            .is_some_and(|player| message.has_signature_from(player.profile.id));
        let filtered = own.then(|| message.content.clone());
        self.chain_chat(
            chain,
            Chained::Deliver {
                source: Rc::clone(source),
                message,
                delivery,
            },
            filtered,
        );
        Ok(())
    }

    pub(in crate::game) fn resolve_message(
        &self,
        message: &MessageText,
        source: &CommandSource,
    ) -> Result<Tag, CommandError> {
        let text = message.text.as_str();
        let Some(first) = message
            .parts
            .first()
            .filter(|_| source.permission >= SELECTOR_LEVEL)
        else {
            return Ok(Text::literal(text).into_tag());
        };
        let mut result = Text::literal(&text[..first.start]);
        let mut read_to = first.start;
        for part in &message.parts {
            let names = self
                .find_entities(&part.selector, source)?
                .into_iter()
                .map(|target| self.display_name_of(target))
                .collect();
            if read_to < part.start {
                result = result.append(Tag::String(text[read_to..part.start].to_owned()));
            }
            result = result.append(format_list(names));
            read_to = part.end;
        }
        if read_to < text.len() {
            result = result.append(Tag::String(text[read_to..].to_owned()));
        }
        Ok(result.into_tag())
    }
}
