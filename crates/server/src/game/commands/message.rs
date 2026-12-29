use std::borrow::Cow;
use std::rc::Rc;

use calcite_brigadier::{BuiltIn, StringReader, SyntaxError};
use calcite_nbt::Tag;

use super::super::functions::Thrown;
use super::super::text::Text;
use crate::world::loot_thrown::LootThrown;

const COMMAND_FAILED: &str = "command.failed";

#[derive(Debug, Clone)]
enum Body {
    Text(Tag),
    Translatable(Cow<'static, str>, Vec<Tag>),
}

#[derive(Debug, Clone)]
pub struct Message {
    body: Body,
    pub exception: Option<Rc<Thrown>>,
}

impl PartialEq for Message {
    fn eq(&self, other: &Message) -> bool {
        self.text() == other.text() && self.exception == other.exception
    }
}

impl Message {
    pub fn plain(text: Tag) -> Message {
        Message {
            body: Body::Text(text),
            exception: None,
        }
    }

    pub fn translatable(key: &str, args: Vec<Tag>) -> Message {
        Message {
            body: Body::Translatable(Cow::Owned(key.to_owned()), args),
            exception: None,
        }
    }

    pub fn translatable_static(key: &'static str, args: Vec<Tag>) -> Message {
        Message {
            body: Body::Translatable(Cow::Borrowed(key), args),
            exception: None,
        }
    }

    pub fn text(&self) -> Tag {
        match &self.body {
            Body::Text(text) => text.clone(),
            Body::Translatable(key, args) => Text::translatable(key, args.clone()).into_tag(),
        }
    }

    pub fn into_text(self) -> Tag {
        match self.body {
            Body::Text(text) => text,
            Body::Translatable(key, args) => Text::translatable(&key, args).into_tag(),
        }
    }

    pub fn translation_key(&self) -> Option<&str> {
        match &self.body {
            Body::Translatable(key, _) => Some(key),
            Body::Text(Tag::Compound(compound)) => match compound.get("translate") {
                Some(Tag::String(key)) => Some(key),
                _ => None,
            },
            Body::Text(_) => None,
        }
    }
}

pub fn runtime_exception(class: &'static str, message: String) -> CommandError {
    SyntaxError::new(Message {
        body: Body::Text(failed_with(&message)),
        exception: Some(Rc::new(Thrown { class, message })),
    })
}

fn failed_with(message: &str) -> Tag {
    let hover = Text::literal(message).into_tag();
    Text::translatable(COMMAND_FAILED, Vec::new())
        .hover_text(hover)
        .into_tag()
}

pub type CommandError = SyntaxError<Message>;

pub fn failure(key: &'static str, args: Vec<Tag>) -> CommandError {
    SyntaxError::new(Message::translatable_static(key, args))
}

pub fn failure_owned(key: String, args: Vec<Tag>) -> CommandError {
    SyntaxError::new(Message {
        body: Body::Translatable(Cow::Owned(key), args),
        exception: None,
    })
}

pub fn unported() -> CommandError {
    failure(COMMAND_FAILED, Vec::new())
}

pub fn escaped(escaped: calcite_loot::Escaped) -> CommandError {
    let thrown = LootThrown::from(escaped);
    runtime_exception(thrown.class, thrown.message)
}

pub fn failure_at(key: &str, args: Vec<Tag>, reader: &StringReader) -> CommandError {
    SyntaxError::at(Message::translatable(key, args), reader)
}

pub fn translation_key(error: &CommandError) -> Option<&str> {
    error.message.translation_key()
}

pub fn string(value: &str) -> Tag {
    Tag::String(value.to_owned())
}

impl From<calcite_snbt::Problem> for Message {
    fn from(problem: calcite_snbt::Problem) -> Message {
        match problem {
            calcite_snbt::Problem::Literal(chars) => Message::from(BuiltIn::LiteralIncorrect {
                expected: calcite_snbt::Problem::expected(chars),
            }),
            calcite_snbt::Problem::Plain(key) => Message::translatable(key, Vec::new()),
            calcite_snbt::Problem::With(key, argument) => {
                Message::translatable(key, vec![Tag::String(argument)])
            }
            calcite_snbt::Problem::TooDeep | calcite_snbt::Problem::Unrecognized => {
                Message::from(BuiltIn::ParseException {
                    message: format!("{problem:?}"),
                })
            }
        }
    }
}

impl From<BuiltIn> for Message {
    fn from(error: BuiltIn) -> Message {
        let (key, args) = match error {
            BuiltIn::DoubleTooLow { found, min } => (
                "argument.double.low",
                vec![Tag::Double(min), Tag::Double(found)],
            ),
            BuiltIn::DoubleTooHigh { found, max } => (
                "argument.double.big",
                vec![Tag::Double(max), Tag::Double(found)],
            ),
            BuiltIn::FloatTooLow { found, min } => (
                "argument.float.low",
                vec![Tag::Float(min), Tag::Float(found)],
            ),
            BuiltIn::FloatTooHigh { found, max } => (
                "argument.float.big",
                vec![Tag::Float(max), Tag::Float(found)],
            ),
            BuiltIn::IntegerTooLow { found, min } => {
                ("argument.integer.low", vec![Tag::Int(min), Tag::Int(found)])
            }
            BuiltIn::IntegerTooHigh { found, max } => {
                ("argument.integer.big", vec![Tag::Int(max), Tag::Int(found)])
            }
            BuiltIn::LongTooLow { found, min } => {
                ("argument.long.low", vec![Tag::Long(min), Tag::Long(found)])
            }
            BuiltIn::LongTooHigh { found, max } => {
                ("argument.long.big", vec![Tag::Long(max), Tag::Long(found)])
            }
            BuiltIn::LiteralIncorrect { expected } => {
                ("argument.literal.incorrect", vec![string(&expected)])
            }
            BuiltIn::ExpectedStartOfQuote => ("parsing.quote.expected.start", Vec::new()),
            BuiltIn::ExpectedEndOfQuote => ("parsing.quote.expected.end", Vec::new()),
            BuiltIn::InvalidEscape { character } => {
                ("parsing.quote.escape", vec![string(&character)])
            }
            BuiltIn::InvalidBool { value } => ("parsing.bool.invalid", vec![string(&value)]),
            BuiltIn::InvalidInt { value } => ("parsing.int.invalid", vec![string(&value)]),
            BuiltIn::ExpectedInt => ("parsing.int.expected", Vec::new()),
            BuiltIn::InvalidLong { value } => ("parsing.long.invalid", vec![string(&value)]),
            BuiltIn::ExpectedLong => ("parsing.long.expected", Vec::new()),
            BuiltIn::InvalidDouble { value } => ("parsing.double.invalid", vec![string(&value)]),
            BuiltIn::ExpectedDouble => ("parsing.double.expected", Vec::new()),
            BuiltIn::InvalidFloat { value } => ("parsing.float.invalid", vec![string(&value)]),
            BuiltIn::ExpectedFloat => ("parsing.float.expected", Vec::new()),
            BuiltIn::ExpectedBool => ("parsing.bool.expected", Vec::new()),
            BuiltIn::ExpectedSymbol { symbol } => ("parsing.expected", vec![string(&symbol)]),
            BuiltIn::UnknownCommand => ("command.unknown.command", Vec::new()),
            BuiltIn::UnknownArgument => ("command.unknown.argument", Vec::new()),
            BuiltIn::ExpectedArgumentSeparator => ("command.expected.separator", Vec::new()),
            BuiltIn::ParseException { message } => ("command.exception", vec![string(&message)]),
        };
        Message::translatable(key, args)
    }
}
