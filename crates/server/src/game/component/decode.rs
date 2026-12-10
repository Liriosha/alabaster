use std::cell::RefCell;

use calcite_brigadier::StringReader;
use calcite_codec::{
    self as codec, DataResult, Either, Fields, either, field, list, non_empty, optional_field,
};
use calcite_nbt::{Compound, Tag};

use super::super::commands::selector::SelectorParser;
use super::super::commands::{CommandError, exception_text, failure};
use super::items::TextItems;
use super::nbt;
use super::style::{self, identifier};
use super::{Argument, Component, Contents, Pattern, ScoreName};

const TYPE_FIELD: &str = "type";
const OBJECT_FIELD: &str = "object";
const DEFAULT_ATLAS: &str = "minecraft:blocks";
const NO_MATCH: &str = "No matching codec found";
const NOT_PRIMITIVE: &str = "This value needs to be parsed as component";
const TRAILING_DATA: &str = "command.trailing_data";
const PROFILE: &str = "minecraft:profile";

#[derive(Clone, Copy)]
enum Kind {
    Text,
    Translatable,
    Keybind,
    Score,
    Selector,
    Nbt,
    Object,
}

const KINDS: [(&str, Kind); 7] = [
    ("text", Kind::Text),
    ("translatable", Kind::Translatable),
    ("keybind", Kind::Keybind),
    ("score", Kind::Score),
    ("selector", Kind::Selector),
    ("nbt", Kind::Nbt),
    ("object", Kind::Object),
];

#[derive(Clone, Copy)]
enum ObjectKind {
    Atlas,
    Player,
}

const OBJECT_KINDS: [(&str, ObjectKind); 2] =
    [("atlas", ObjectKind::Atlas), ("player", ObjectKind::Player)];

#[derive(Default)]
pub struct Decoding {
    thrown: RefCell<Option<String>>,
    named: RefCell<calcite_registries::Named>,
}

impl Decoding {
    pub fn new() -> Decoding {
        Decoding::default()
    }

    pub(super) fn name(&self, references: impl IntoIterator<Item = (&'static str, String)>) {
        self.named.borrow_mut().extend(references);
    }

    pub fn take_named(&self) -> calcite_registries::Named {
        self.named.take()
    }

    pub fn thrown(&self) -> Option<String> {
        self.thrown.borrow().clone()
    }

    pub(crate) fn throw<'a, T>(&self, message: String) -> DataResult<'a, T> {
        self.thrown.borrow_mut().get_or_insert(message);
        DataResult::fixed("thrown")
    }
}

pub fn decode<'a>(decoding: &Decoding, tag: &'a Tag) -> DataResult<'a, Component> {
    let special = either(codec::string(tag), || {
        non_empty(list(tag, |element| decode(decoding, element)))
    });
    either(special, || full(decoding, tag)).map(|decoded| match decoded {
        Either::Left(Either::Left(text)) => Component::literal(text),
        Either::Left(Either::Right(parts)) => from_list(parts),
        Either::Right(component) => component,
    })
}

fn from_list(parts: Vec<Component>) -> Component {
    let mut parts = parts.into_iter();
    let mut result = parts.next().unwrap_or_else(Component::empty);
    result.siblings.extend(parts);
    result
}

fn full<'a>(decoding: &Decoding, tag: &'a Tag) -> DataResult<'a, Component> {
    codec::map(tag).flat_map(|map| {
        let mut fields = Fields::new();
        let contents = fields.take(contents(decoding, map));
        let siblings = fields.take(
            optional_field(map, "extra", |extra| {
                non_empty(list(extra, |element| decode(decoding, element)))
            })
            .map(Option::unwrap_or_default),
        );
        let style = fields.take(style::decode_style(decoding, map));
        fields.finish(|| {
            Some(Component {
                contents: contents?,
                siblings: siblings?,
                style: style?,
            })
        })
    })
}

fn contents<'a>(decoding: &Decoding, map: &'a Compound) -> DataResult<'a, Contents> {
    legacy_matcher(map, TYPE_FIELD, &KINDS, |kind| {
        kind_contents(decoding, kind, map)
    })
}

pub(super) fn legacy_matcher<'a, K: Copy, T>(
    map: &'a Compound,
    type_field: &'static str,
    kinds: &[(&str, K)],
    mut decode_kind: impl FnMut(K) -> DataResult<'a, T>,
) -> DataResult<'a, T> {
    if map.get(type_field).is_some() {
        return field(map, type_field, |tag| {
            codec::string(tag).flat_map(|name| by_id(kinds, name))
        })
        .flat_map(decode_kind);
    }
    for (_, kind) in kinds {
        let result = decode_kind(*kind);
        if result.is_success() {
            return result;
        }
    }
    DataResult::fixed(NO_MATCH)
}

pub(super) fn by_id<'a, T: Copy>(table: &[(&str, T)], id: String) -> DataResult<'a, T> {
    match table.iter().find(|(name, _)| *name == id) {
        Some((_, value)) => DataResult::Success(*value),
        None => DataResult::error(move || format!("Unknown element id: {id}")),
    }
}

fn kind_contents<'a>(
    decoding: &Decoding,
    kind: Kind,
    map: &'a Compound,
) -> DataResult<'a, Contents> {
    match kind {
        Kind::Text => field(map, "text", codec::string).map(Contents::Text),
        Kind::Translatable => translatable(decoding, map),
        Kind::Keybind => field(map, "keybind", codec::string).map(Contents::Keybind),
        Kind::Score => field(map, "score", |tag| codec::map(tag).flat_map(score)),
        Kind::Selector => {
            let mut fields = Fields::new();
            let pattern = fields.take(field(map, "selector", pattern));
            let separator = fields.take(optional_field(map, "separator", |tag| {
                decode(decoding, tag)
            }));
            fields.finish(|| {
                Some(Contents::Selector {
                    pattern: pattern?,
                    separator: separator?.map(Box::new),
                })
            })
        }
        Kind::Nbt => nbt::contents(decoding, map),
        Kind::Object => object(decoding, map),
    }
}

fn translatable<'a>(decoding: &Decoding, map: &'a Compound) -> DataResult<'a, Contents> {
    let mut fields = Fields::new();
    let key = fields.take(field(map, "translate", codec::string));
    let fallback = fields.take(codec::lenient_optional_field(
        map,
        "fallback",
        codec::string,
    ));
    let args = fields.take(optional_field(map, "with", |tag| {
        list(tag, |element| argument(decoding, element))
    }));
    fields.finish(|| {
        Some(Contents::Translatable {
            key: key?,
            fallback: fallback?,
            args: args?.unwrap_or_default(),
        })
    })
}

fn argument<'a>(decoding: &Decoding, tag: &'a Tag) -> DataResult<'a, Argument> {
    let primitive = match tag {
        Tag::String(_)
        | Tag::Byte(_)
        | Tag::Short(_)
        | Tag::Int(_)
        | Tag::Long(_)
        | Tag::Float(_)
        | Tag::Double(_) => DataResult::Success(tag.clone()),
        _ => DataResult::fixed(NOT_PRIMITIVE),
    };
    either(primitive, || decode(decoding, tag)).map(|decoded| match decoded {
        Either::Left(value) => Argument::Value(value),
        Either::Right(component) => match component.collapsed() {
            Some(text) => Argument::Value(Tag::String(text.to_owned())),
            None => Argument::Component(Box::new(component)),
        },
    })
}

fn score(map: &Compound) -> DataResult<'_, Contents> {
    let mut fields = Fields::new();
    let name = fields.take(field(map, "name", |tag| {
        either(pattern(tag), || codec::string(tag)).map(|name| match name {
            Either::Left(pattern) => ScoreName::Selector(pattern),
            Either::Right(name) => ScoreName::Name(name),
        })
    }));
    let objective = fields.take(field(map, "objective", codec::string));
    fields.finish(|| {
        Some(Contents::Score {
            name: name?,
            objective: objective?,
        })
    })
}

pub(super) fn pattern(tag: &Tag) -> DataResult<'_, Pattern> {
    codec::string(tag).flat_map(|source| {
        match compile(&source, |reader| SelectorParser::new(reader, true).parse()) {
            Ok(selector) => DataResult::Success(Pattern {
                source,
                selector: Box::new(selector),
            }),
            Err(error) => {
                let text = exception_text(&error);
                DataResult::error(move || format!("Invalid selector component: {source}: {text}"))
            }
        }
    })
}

pub(super) fn compile<'s, T, E: From<CommandError>>(
    source: &'s str,
    parse: impl FnOnce(&mut StringReader<'s>) -> Result<T, E>,
) -> Result<T, E> {
    let mut reader = StringReader::new(source);
    let value = parse(&mut reader)?;
    if reader.can_read() {
        let trailing = format!("{}[{}]", reader.read_so_far(), reader.remaining());
        return Err(E::from(failure(TRAILING_DATA, vec![Tag::String(trailing)])));
    }
    Ok(value)
}

fn object<'a>(decoding: &Decoding, map: &'a Compound) -> DataResult<'a, Contents> {
    let mut fields = Fields::new();
    let info = fields.take(object_info(decoding, map));
    let fallback = fields.take(optional_field(map, "fallback", |tag| decode(decoding, tag)));
    fields.finish(|| {
        let fallback = fallback?.map(Box::new);
        Some(match info? {
            ObjectInfo::Atlas { atlas, sprite } => Contents::Object {
                atlas,
                sprite,
                fallback,
            },
            ObjectInfo::Player { profile, hat } => Contents::PlayerHead {
                profile,
                hat,
                fallback,
            },
        })
    })
}

enum ObjectInfo {
    Atlas { atlas: String, sprite: String },
    Player { profile: Compound, hat: bool },
}

fn profile<'a>(decoding: &Decoding, tag: &'a Tag) -> DataResult<'a, Compound> {
    let id = calcite_items::component_id(PROFILE).expect("the profile component is registered");
    calcite_items::decode_component(&TextItems { decoding }, id, tag).flat_map(|value| {
        match calcite_items::encode_component(id, &value).into_java_order() {
            Tag::Compound(profile) => DataResult::Success(profile),
            _ => DataResult::fixed(NO_MATCH),
        }
    })
}

fn object_info<'a>(decoding: &Decoding, map: &'a Compound) -> DataResult<'a, ObjectInfo> {
    legacy_matcher(map, OBJECT_FIELD, &OBJECT_KINDS, |kind| {
        object_kind(decoding, kind, map)
    })
}

fn object_kind<'a>(
    decoding: &Decoding,
    kind: ObjectKind,
    map: &'a Compound,
) -> DataResult<'a, ObjectInfo> {
    match kind {
        ObjectKind::Atlas => {
            let mut fields = Fields::new();
            let atlas = fields.take(optional_field(map, "atlas", identifier));
            let sprite = fields.take(field(map, "sprite", identifier));
            fields.finish(|| {
                Some(ObjectInfo::Atlas {
                    atlas: atlas?.unwrap_or_else(|| DEFAULT_ATLAS.to_owned()),
                    sprite: sprite?,
                })
            })
        }
        ObjectKind::Player => {
            let mut fields = Fields::new();
            let profile = fields.take(field(map, "player", |tag| profile(decoding, tag)));
            let hat = fields.take(optional_field(map, "hat", codec::boolean));
            fields.finish(|| {
                Some(ObjectInfo::Player {
                    profile: profile?,
                    hat: hat?.unwrap_or(true),
                })
            })
        }
    }
}
