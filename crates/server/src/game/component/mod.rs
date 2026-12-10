mod decode;
mod encode;
mod items;
mod nbt;
mod resolve;
mod style;

use calcite_nbt::{Compound, Tag};

use super::commands::nbt_path::NbtPath;
use super::commands::selector::EntitySelector;

pub use calcite_items::json_length;
pub use decode::{Decoding, decode};
pub use encode::{encode, encode_style};
pub use items::{install_text_codecs, registry_text};
pub use style::{NAMED_COLORS, decode_style};

pub const PLAYER_ENTITY: &str = "minecraft:player";
const GRAY: TextColor = TextColor::Named("gray");
const LIST_SEPARATOR: &str = ", ";
const TELL_COMMAND: &str = "/tell";
const SQUARE_BRACKETS: &str = "chat.square_brackets";

#[derive(Clone, Debug, PartialEq)]
pub struct Component {
    pub contents: Contents,
    pub siblings: Vec<Component>,
    pub style: Style,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Contents {
    Text(String),
    Translatable {
        key: String,
        fallback: Option<String>,
        args: Vec<Argument>,
    },
    Keybind(String),
    Score {
        name: ScoreName,
        objective: String,
    },
    Selector {
        pattern: Pattern,
        separator: Option<Box<Component>>,
    },
    Nbt {
        path: Box<NbtPath>,
        interpret: bool,
        plain: bool,
        separator: Option<Box<Component>>,
        source: DataSource,
    },
    Object {
        atlas: String,
        sprite: String,
        fallback: Option<Box<Component>>,
    },
    PlayerHead {
        profile: Compound,
        hat: bool,
        fallback: Option<Box<Component>>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum DataSource {
    Entity(Pattern),
    Block(String, super::commands::coordinates::Coordinates),
    Storage(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Argument {
    Value(Tag),
    Component(Box<Component>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScoreName {
    Selector(Pattern),
    Name(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub source: String,
    pub selector: Box<EntitySelector>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextColor {
    Named(&'static str),
    Rgb(i32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub color: Option<TextColor>,
    pub shadow_color: Option<i32>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underlined: Option<bool>,
    pub strikethrough: Option<bool>,
    pub obfuscated: Option<bool>,
    pub click_event: Option<ClickEvent>,
    pub hover_event: Option<Box<HoverEvent>>,
    pub insertion: Option<String>,
    pub font: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClickEvent {
    OpenUrl(String),
    RunCommand(String),
    SuggestCommand(String),
    ChangePage(i32),
    CopyToClipboard(String),
    Custom { id: String, payload: Option<Tag> },
    ShowDialog(Tag),
}

#[derive(Clone, Debug, PartialEq)]
pub enum HoverEvent {
    Text(Component),
    Item(Box<calcite_items::ItemStack>),
    Entity {
        id: String,
        uuid: u128,
        name: Option<Component>,
    },
}

impl Component {
    pub fn literal(text: String) -> Component {
        Component::from(Contents::Text(text))
    }

    pub fn empty() -> Component {
        Component::literal(String::new())
    }

    pub fn in_square_brackets(self) -> Component {
        Component::from(Contents::Translatable {
            key: SQUARE_BRACKETS.to_owned(),
            fallback: None,
            args: vec![Argument::Component(Box::new(self))],
        })
    }

    pub fn with_style(mut self, style: &Style) -> Component {
        self.style = style.clone().apply_to(self.style);
        self
    }

    pub fn without_click(&self) -> Component {
        Component {
            contents: self.contents.clone(),
            siblings: self.siblings.iter().map(Component::without_click).collect(),
            style: Style {
                click_event: None,
                ..self.style.clone()
            },
        }
    }

    pub fn collapsed(&self) -> Option<&str> {
        match &self.contents {
            Contents::Text(text) if self.siblings.is_empty() && self.style.is_empty() => Some(text),
            _ => None,
        }
    }
}

impl From<Contents> for Component {
    fn from(contents: Contents) -> Component {
        Component {
            contents,
            siblings: Vec::new(),
            style: Style::default(),
        }
    }
}

impl Style {
    pub fn is_empty(&self) -> bool {
        self.color.is_none()
            && self.shadow_color.is_none()
            && self.bold.is_none()
            && self.italic.is_none()
            && self.underlined.is_none()
            && self.strikethrough.is_none()
            && self.obfuscated.is_none()
            && self.click_event.is_none()
            && self.hover_event.is_none()
            && self.insertion.is_none()
            && self.font.is_none()
    }

    pub fn apply_to(self, other: Style) -> Style {
        Style {
            color: self.color.or(other.color),
            shadow_color: self.shadow_color.or(other.shadow_color),
            bold: self.bold.or(other.bold),
            italic: self.italic.or(other.italic),
            underlined: self.underlined.or(other.underlined),
            strikethrough: self.strikethrough.or(other.strikethrough),
            obfuscated: self.obfuscated.or(other.obfuscated),
            click_event: self.click_event.or(other.click_event),
            hover_event: self.hover_event.or(other.hover_event),
            insertion: self.insertion.or(other.insertion),
            font: self.font.or(other.font),
        }
    }
}

pub fn decorate_player_name(component: Component, name: &str, uuid: u128) -> Component {
    let style = Style {
        click_event: Some(ClickEvent::SuggestCommand(format!(
            "{TELL_COMMAND} {name} "
        ))),
        hover_event: Some(Box::new(HoverEvent::Entity {
            id: PLAYER_ENTITY.to_owned(),
            uuid,
            name: Some(Component::literal(name.to_owned())),
        })),
        insertion: Some(name.to_owned()),
        ..Style::default()
    };
    component.with_style(&style)
}

pub fn default_separator() -> Component {
    let style = Style {
        color: Some(GRAY),
        ..Style::default()
    };
    Component::literal(LIST_SEPARATOR.to_owned()).with_style(&style)
}
