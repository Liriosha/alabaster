use calcite_java::{double_to_string, float_to_string};
use calcite_nbt::{Compound, Tag, quote_and_escape};

use super::component::{Component, Style, TextColor};

const MAX_DEPTH: usize = 64;
const MAX_ELEMENTS: usize = 128;
const INLINE_LIST_THRESHOLD: usize = 8;
const KEY_COLOR: TextColor = TextColor::Named("aqua");
const STRING_COLOR: TextColor = TextColor::Named("green");
const NUMBER_COLOR: TextColor = TextColor::Named("gold");
const NUMBER_TYPE_COLOR: TextColor = TextColor::Named("red");
const FOLDED_COLOR: TextColor = TextColor::Named("gray");
const ELEMENT_SPACING: &str = " ";
const ENTRY_INDENT: &str = "";

#[derive(Clone, Copy)]
enum Token {
    Folded,
    ElementSeparator,
    ListClose,
    ListOpen,
    ListTypeSeparator,
    StructClose,
    StructOpen,
    NameValueSeparator,
    ByteSuffix,
    ByteArrayPrefix,
    ShortSuffix,
    IntArrayPrefix,
    LongSuffix,
    LongArrayPrefix,
    FloatSuffix,
    DoubleSuffix,
}

impl Token {
    fn text(self) -> &'static str {
        match self {
            Token::Folded => "<...>",
            Token::ElementSeparator => ",",
            Token::ListClose => "]",
            Token::ListOpen => "[",
            Token::ListTypeSeparator => ";",
            Token::StructClose => "}",
            Token::StructOpen => "{",
            Token::NameValueSeparator => ":",
            Token::ByteSuffix => "b",
            Token::ByteArrayPrefix => "B",
            Token::ShortSuffix => "s",
            Token::IntArrayPrefix => "I",
            Token::LongSuffix | Token::LongArrayPrefix => "L",
            Token::FloatSuffix => "f",
            Token::DoubleSuffix => "d",
        }
    }

    fn color(self) -> Option<TextColor> {
        match self {
            Token::Folded => Some(FOLDED_COLOR),
            Token::ByteSuffix
            | Token::ByteArrayPrefix
            | Token::ShortSuffix
            | Token::IntArrayPrefix
            | Token::LongSuffix
            | Token::LongArrayPrefix
            | Token::FloatSuffix
            | Token::DoubleSuffix => Some(NUMBER_TYPE_COLOR),
            Token::ElementSeparator
            | Token::ListClose
            | Token::ListOpen
            | Token::ListTypeSeparator
            | Token::StructClose
            | Token::StructOpen
            | Token::NameValueSeparator => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Styling {
    Rich,
    Plain,
}

pub fn pretty(tag: &Tag, styling: Styling) -> Component {
    let mut printer = Printer {
        parts: Vec::new(),
        depth: 0,
        styling,
    };
    printer.visit(tag);
    let mut result = Component::empty();
    result.siblings = printer.parts;
    result
}

struct Printer {
    parts: Vec<Component>,
    depth: usize,
    styling: Styling,
}

impl Printer {
    fn plain(&mut self, text: &str) {
        self.parts.push(Component::literal(text.to_owned()));
    }

    fn styled(&mut self, text: &str, color: TextColor) {
        let part = self.styled_part(text, color);
        self.parts.push(part);
    }

    fn styled_part(&self, text: &str, color: TextColor) -> Component {
        let part = Component::literal(text.to_owned());
        match self.styling {
            Styling::Rich => part.with_style(&Style {
                color: Some(color),
                ..Style::default()
            }),
            Styling::Plain => part,
        }
    }

    fn token(&mut self, token: Token) {
        match token.color() {
            Some(color) => self.styled(token.text(), color),
            None => self.plain(token.text()),
        }
    }

    fn number(&mut self, text: &str, suffix: Option<Token>) {
        self.styled(text, NUMBER_COLOR);
        if let Some(suffix) = suffix {
            self.token(suffix);
        }
    }

    fn visit(&mut self, tag: &Tag) {
        match tag {
            Tag::String(value) => {
                let quoted = quote_and_escape(value);
                let (quote, inner) = (&quoted[..1], &quoted[1..quoted.len() - 1]);
                self.plain(quote);
                self.styled(inner, STRING_COLOR);
                self.plain(quote);
            }
            Tag::Byte(value) => self.number(&value.to_string(), Some(Token::ByteSuffix)),
            Tag::Short(value) => self.number(&value.to_string(), Some(Token::ShortSuffix)),
            Tag::Int(value) => self.number(&value.to_string(), None),
            Tag::Long(value) => self.number(&value.to_string(), Some(Token::LongSuffix)),
            Tag::Float(value) => self.number(
                &float_to_string(calcite_nbt::unsigned_zero_f32(*value)),
                Some(Token::FloatSuffix),
            ),
            Tag::Double(value) => self.number(
                &double_to_string(calcite_nbt::unsigned_zero(*value)),
                Some(Token::DoubleSuffix),
            ),
            Tag::ByteArray(values) => {
                self.array(Token::ByteArrayPrefix, values, Some(Token::ByteSuffix))
            }
            Tag::IntArray(values) => self.array(Token::IntArrayPrefix, values, None),
            Tag::LongArray(values) => {
                self.array(Token::LongArrayPrefix, values, Some(Token::LongSuffix))
            }
            Tag::List(list) => self.list(list),
            Tag::Compound(compound) => self.compound(compound),
        }
    }

    fn array<T: ToString>(&mut self, prefix: Token, values: &[T], suffix: Option<Token>) {
        self.token(Token::ListOpen);
        self.token(prefix);
        self.token(Token::ListTypeSeparator);
        for (index, value) in values.iter().enumerate().take(MAX_ELEMENTS) {
            self.plain(ELEMENT_SPACING);
            self.number(&value.to_string(), suffix);
            if index != values.len() - 1 {
                self.token(Token::ElementSeparator);
            }
        }
        if values.len() > MAX_ELEMENTS {
            self.token(Token::Folded);
        }
        self.token(Token::ListClose);
    }

    fn list(&mut self, list: &[Tag]) {
        if list.is_empty() {
            self.token(Token::ListOpen);
            self.token(Token::ListClose);
            return;
        }
        if self.depth >= MAX_DEPTH {
            self.token(Token::ListOpen);
            self.token(Token::Folded);
            self.token(Token::ListClose);
            return;
        }
        let wraps =
            list.len() < INLINE_LIST_THRESHOLD && list.iter().any(|element| !is_numeric(element));
        self.token(Token::ListOpen);
        if !wraps {
            for (index, element) in list.iter().enumerate() {
                if index != 0 {
                    self.token(Token::ElementSeparator);
                    self.plain(ELEMENT_SPACING);
                }
                self.nested(element);
            }
            self.token(Token::ListClose);
            return;
        }
        for (index, element) in list.iter().enumerate().take(MAX_ELEMENTS) {
            self.plain(ENTRY_INDENT);
            self.nested(element);
            if index != list.len() - 1 {
                self.token(Token::ElementSeparator);
                self.plain(ELEMENT_SPACING);
            }
        }
        self.token(Token::ListClose);
    }

    fn compound(&mut self, compound: &Compound) {
        if compound.is_empty() {
            self.token(Token::StructOpen);
            self.token(Token::StructClose);
            return;
        }
        if self.depth >= MAX_DEPTH {
            self.token(Token::StructOpen);
            self.token(Token::Folded);
            self.token(Token::StructClose);
            return;
        }
        self.token(Token::StructOpen);
        let count = compound.len();
        for (index, (key, value)) in compound.iter_java_order().enumerate() {
            self.plain(ENTRY_INDENT);
            self.key(key);
            self.token(Token::NameValueSeparator);
            self.plain(ELEMENT_SPACING);
            self.nested(value);
            if index + 1 != count {
                self.token(Token::ElementSeparator);
                self.plain(ELEMENT_SPACING);
            }
        }
        self.token(Token::StructClose);
    }

    fn key(&mut self, key: &str) {
        let simple = !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'));
        if simple {
            self.styled(key, KEY_COLOR);
            return;
        }
        let quoted = quote_and_escape(key);
        let (quote, inner) = (&quoted[..1], &quoted[1..quoted.len() - 1]);
        let mut text = Component::literal(quote.to_owned());
        text.siblings.push(self.styled_part(inner, KEY_COLOR));
        text.siblings.push(Component::literal(quote.to_owned()));
        self.parts.push(text);
    }

    fn nested(&mut self, tag: &Tag) {
        self.depth += 1;
        self.visit(tag);
        self.depth -= 1;
    }
}

fn is_numeric(tag: &Tag) -> bool {
    matches!(
        tag,
        Tag::Byte(_) | Tag::Short(_) | Tag::Int(_) | Tag::Long(_) | Tag::Float(_) | Tag::Double(_)
    )
}
