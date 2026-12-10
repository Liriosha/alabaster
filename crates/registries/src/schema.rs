use calcite_codec::DataResult;
use calcite_codec::json::Members;
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;

use crate::decode::Decoding;
use crate::value::Value;

pub enum Schema {
    Unit,
    Bool,
    Int(IntRange),
    Long,
    Float(FloatRange),
    Double(DoubleRange),
    String,
    Identifier,
    Enum(&'static [&'static str]),
    Text,
    Reference(Reference),
    HolderSet(&'static str),
    Holders(HolderSetShape),
    List(ListShape),
    Compact(&'static Schema),
    Map(&'static Schema, &'static Schema),
    Record(&'static [Field]),
    Either(&'static Schema, &'static Schema),
    Dispatch(Dispatch),
    Custom(&'static dyn Custom),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RangeMessage {
    Outside,
    Within,
    NonNegative,
    Positive,
}

#[derive(Clone, Copy)]
pub struct IntRange {
    pub min: i32,
    pub max: i32,
    pub message: Option<RangeMessage>,
}

#[derive(Clone, Copy)]
pub struct FloatRange {
    pub min: f32,
    pub max: f32,
    pub min_exclusive: bool,
    pub message: Option<RangeMessage>,
}

#[derive(Clone, Copy)]
pub struct DoubleRange {
    pub min: f64,
    pub max: f64,
    pub message: Option<RangeMessage>,
}

pub struct Reference {
    pub registry: &'static str,
    pub inline: Option<&'static Schema>,
    pub kind: ReferenceKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReferenceKind {
    File,
    Fixed,
    ByName,
}

pub struct HolderSetShape {
    pub registry: &'static str,
    pub inline: &'static Schema,
    pub always_list: bool,
}

pub struct ListShape {
    pub element: &'static Schema,
    pub min: usize,
    pub max: usize,
}

#[derive(Clone, Copy)]
pub struct Field {
    pub name: &'static str,
    pub schema: &'static Schema,
    pub presence: Presence,
}

#[derive(Clone, Copy)]
pub enum Presence {
    Required,
    Optional,
    Default(Preset),
    Filtered(Preset),
    Always(Preset),
    Lenient(Preset),
    LenientOptional,
    Inline,
}

#[derive(Clone, Copy)]
pub enum Preset {
    Bool(bool),
    Int(i32),
    Float(f32),
    Double(f64),
    Str(&'static str),
    EmptyList,
    Built(fn() -> Value),
}

pub struct Dispatch {
    pub key: &'static str,
    pub kinds: Kinds,
    pub cases: &'static [Case],
}

#[derive(Clone, Copy)]
pub enum Kinds {
    Registry(&'static str),
    Names,
}

pub struct Case {
    pub name: &'static str,
    pub body: &'static Schema,
}

pub trait Custom: Sync {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value>;
    fn encode(&self, value: &Value) -> Tag;

    fn decode_members<'a>(&self, _: &Decoding, _: &'a Members) -> DataResult<'a, Value> {
        panic!("this custom codec is not a map codec")
    }

    fn hash(&self, value: &Value) -> u32 {
        calcite_items::hashing::nbt(&self.encode(value))
    }

    fn hash_entries(&self, value: &Value) -> Vec<(u32, u32)> {
        crate::hash::tag_entries(&self.encode(value))
    }
}

impl Preset {
    pub fn value(&self) -> Value {
        match *self {
            Preset::Bool(value) => Value::Bool(value),
            Preset::Int(value) => Value::Int(value),
            Preset::Float(value) => Value::Float(value),
            Preset::Double(value) => Value::Double(value),
            Preset::Str(value) => Value::String(value.to_owned()),
            Preset::EmptyList => Value::List(Vec::new()),
            Preset::Built(build) => build(),
        }
    }
}

pub const INT: Schema = Schema::Int(IntRange {
    min: i32::MIN,
    max: i32::MAX,
    message: None,
});
pub const NON_NEGATIVE_INT: Schema = Schema::Int(IntRange {
    min: 0,
    max: i32::MAX,
    message: Some(RangeMessage::NonNegative),
});
pub const POSITIVE_INT: Schema = Schema::Int(IntRange {
    min: 1,
    max: i32::MAX,
    message: Some(RangeMessage::Positive),
});
pub const FLOAT: Schema = Schema::Float(FloatRange {
    min: f32::NEG_INFINITY,
    max: f32::INFINITY,
    min_exclusive: false,
    message: None,
});
pub const NON_NEGATIVE_FLOAT: Schema = Schema::Float(FloatRange {
    min: 0.0,
    max: f32::MAX,
    min_exclusive: false,
    message: Some(RangeMessage::NonNegative),
});
pub const POSITIVE_FLOAT: Schema = Schema::Float(FloatRange {
    min: 0.0,
    max: f32::MAX,
    min_exclusive: true,
    message: Some(RangeMessage::Positive),
});
pub const DOUBLE: Schema = Schema::Double(DoubleRange {
    min: f64::NEG_INFINITY,
    max: f64::INFINITY,
    message: None,
});

pub const fn int_range(min: i32, max: i32) -> Schema {
    Schema::Int(IntRange {
        min,
        max,
        message: Some(RangeMessage::Within),
    })
}

pub const fn codec_int_range(min: i32, max: i32) -> Schema {
    Schema::Int(IntRange {
        min,
        max,
        message: Some(RangeMessage::Outside),
    })
}

pub const fn float_range(min: f32, max: f32) -> Schema {
    Schema::Float(FloatRange {
        min,
        max,
        min_exclusive: false,
        message: Some(RangeMessage::Within),
    })
}

pub const fn codec_float_range(min: f32, max: f32) -> Schema {
    Schema::Float(FloatRange {
        min,
        max,
        min_exclusive: false,
        message: Some(RangeMessage::Outside),
    })
}

pub const fn codec_double_range(min: f64, max: f64) -> Schema {
    Schema::Double(DoubleRange {
        min,
        max,
        message: Some(RangeMessage::Outside),
    })
}

pub const fn list(element: &'static Schema) -> Schema {
    Schema::List(ListShape {
        element,
        min: 0,
        max: usize::MAX,
    })
}

pub const fn non_empty_list(element: &'static Schema) -> Schema {
    Schema::List(ListShape {
        element,
        min: 1,
        max: usize::MAX,
    })
}

pub const fn reference(registry: &'static str) -> Schema {
    Schema::Reference(Reference {
        registry,
        inline: None,
        kind: ReferenceKind::File,
    })
}

pub const fn fixed_reference(registry: &'static str) -> Schema {
    Schema::Reference(Reference {
        registry,
        inline: None,
        kind: ReferenceKind::Fixed,
    })
}

pub const fn by_name(registry: &'static str) -> Schema {
    Schema::Reference(Reference {
        registry,
        inline: None,
        kind: ReferenceKind::ByName,
    })
}

pub const fn holder(registry: &'static str, inline: &'static Schema) -> Schema {
    Schema::Reference(Reference {
        registry,
        inline: Some(inline),
        kind: ReferenceKind::File,
    })
}

pub const fn required(name: &'static str, schema: &'static Schema) -> Field {
    Field {
        name,
        schema,
        presence: Presence::Required,
    }
}

pub const fn optional(name: &'static str, schema: &'static Schema) -> Field {
    Field {
        name,
        schema,
        presence: Presence::Optional,
    }
}

pub const fn defaulted(name: &'static str, schema: &'static Schema, preset: Preset) -> Field {
    Field {
        name,
        schema,
        presence: Presence::Default(preset),
    }
}

pub const fn filtered(name: &'static str, schema: &'static Schema, preset: Preset) -> Field {
    Field {
        name,
        schema,
        presence: Presence::Filtered(preset),
    }
}

pub const fn always(name: &'static str, schema: &'static Schema, preset: Preset) -> Field {
    Field {
        name,
        schema,
        presence: Presence::Always(preset),
    }
}

pub const fn lenient(name: &'static str, schema: &'static Schema, preset: Preset) -> Field {
    Field {
        name,
        schema,
        presence: Presence::Lenient(preset),
    }
}

pub const fn lenient_optional(name: &'static str, schema: &'static Schema) -> Field {
    Field {
        name,
        schema,
        presence: Presence::LenientOptional,
    }
}

pub const fn inline(schema: &'static Schema) -> Field {
    Field {
        name: "",
        schema,
        presence: Presence::Inline,
    }
}

pub const fn case(name: &'static str, body: &'static Schema) -> Case {
    Case { name, body }
}

impl Schema {
    pub fn fields(&self) -> &'static [Field] {
        match self {
            Schema::Record(fields) => fields,
            _ => &[],
        }
    }

    pub fn case_name(&self, index: u16) -> &'static str {
        match self {
            Schema::Dispatch(dispatch) => dispatch.cases[usize::from(index)].name,
            Schema::Either(_, second) => second.case_name(index),
            _ => panic!("only a dispatch codec has cases"),
        }
    }

    pub fn field_index(&self, name: &str) -> Option<usize> {
        self.fields().iter().position(|field| field.name == name)
    }
}
