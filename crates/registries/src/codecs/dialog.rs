use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Either, either};
use calcite_items::{Context, Stored, decode_patch};
use calcite_java::character::is_letter_or_digit;
use calcite_java::json::JsonElement;
use calcite_nbt::{Compound, Tag};

use crate::decode::{Decoding, decode, record};
use crate::encode::encode;
use crate::hash::{entries, hash};
use crate::schema::{
    Custom, Dispatch, FLOAT, Field, HolderSetShape, Kinds, POSITIVE_FLOAT, POSITIVE_INT, Preset,
    Schema, by_name, case, defaulted, holder, inline, int_range, non_empty_list, optional,
    required,
};
use crate::text::{converted, dynamic};
use crate::value::Value;

const DIALOGS: &str = "minecraft:dialog";

pub static DIALOG: Schema = holder(DIALOGS, &DIALOG_DIRECT);
static DIALOG_LIST: Schema = Schema::Holders(HolderSetShape {
    registry: DIALOGS,
    inline: &DIALOG_DIRECT,
    always_list: false,
});
static WIDTH: Schema = int_range(1, 1024);
static ITEM_SIDE: Schema = int_range(1, 256);
static TEXT_HEIGHT: Schema = int_range(1, 512);
static COUNT: Schema = int_range(1, 99);
static ITEM: Schema = by_name("minecraft:item");

pub struct Checked {
    fields: &'static [Field],
    check: fn(&Value) -> Option<String>,
}

impl Custom for Checked {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        json::map(input).flat_map(|members| self.decode_members(decoding, members))
    }

    fn decode_members<'a>(
        &self,
        decoding: &Decoding,
        members: &'a Members,
    ) -> DataResult<'a, Value> {
        let check = self.check;
        record(decoding, self.fields, members).flat_map(move |value| match check(&value) {
            Some(message) => DataResult::error(move || message),
            None => DataResult::Success(value),
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        encode(&Schema::Record(self.fields), value)
    }

    fn hash(&self, value: &Value) -> u32 {
        hash(&Schema::Record(self.fields), value)
    }

    fn hash_entries(&self, value: &Value) -> Vec<(u32, u32)> {
        entries(&Schema::Record(self.fields), value)
    }
}

pub struct VariableName;

impl Custom for VariableName {
    fn decode<'a>(&self, _: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        json::string(input).flat_map(|name| {
            if name.encode_utf16().all(|unit| {
                char::from_u32(u32::from(unit)).is_some_and(|c| c.is_alphanumeric() || c == '_')
            }) {
                DataResult::Success(Value::String(name.to_owned()))
            } else {
                DataResult::error(move || format!("{name} is not a valid input name"))
            }
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        Tag::String(value.text().to_owned())
    }
}

pub struct ValidString {
    check: fn(&str) -> Option<String>,
}

impl Custom for ValidString {
    fn decode<'a>(&self, _: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let check = self.check;
        json::string(input).flat_map(move |text| match check(text) {
            Some(message) => DataResult::error(move || message),
            None => DataResult::Success(Value::String(text.to_owned())),
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        Tag::String(value.text().to_owned())
    }
}

const DELETE: u16 = 127;
const SECTION_SIGN: u16 = 167;
const SPACE: u16 = 32;
const UNDERSCORE: u16 = 95;

fn chat_error(text: &str) -> Option<String> {
    let disallowed = text
        .encode_utf16()
        .find(|&unit| unit < SPACE || unit == DELETE || unit == SECTION_SIGN)?;
    Some(format!(
        "Disallowed chat character: '{}'",
        char::from_u32(u32::from(disallowed)).unwrap_or(char::REPLACEMENT_CHARACTER)
    ))
}

fn template_problem(input: &str) -> Option<String> {
    let mut start = 0;
    let mut index = input.find('$');
    while let Some(at) = index {
        if input[at + 1..].starts_with('(') {
            let Some(end) = input[at + 1..].find(')').map(|offset| at + 1 + offset) else {
                return Some("Unterminated macro variable".to_owned());
            };
            let variable = &input[at + 2..end];
            if !variable
                .encode_utf16()
                .all(|unit| is_letter_or_digit(unit) || unit == UNDERSCORE)
            {
                return Some(format!("Invalid macro variable name '{variable}'"));
            }
            start = end + 1;
            index = input[start..].find('$').map(|offset| start + offset);
        } else {
            index = input[at + 1..].find('$').map(|offset| at + 1 + offset);
        }
    }
    (start == 0).then(|| "No variables in macro".to_owned())
}

fn template_error(input: &str) -> Option<String> {
    template_problem(input).map(|problem| format!("Failed to parse template {input}: {problem}"))
}

static URL: Schema = Schema::Custom(&ValidString {
    check: calcite_java::uri::untrusted_link_error,
});
static CHAT_STRING: Schema = Schema::Custom(&ValidString { check: chat_error });
static TEMPLATE: Schema = Schema::Custom(&ValidString {
    check: template_error,
});

pub struct Payload;

impl Custom for Payload {
    fn decode<'a>(&self, _: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let source = json::nbt_source(input).and_then(|text| Stored.snbt(&text).ok());
        DataResult::Success(Value::Nbt(source.unwrap_or_else(|| dynamic(input))))
    }

    fn encode(&self, value: &Value) -> Tag {
        value.nbt().clone()
    }
}

pub struct Components;

impl Custom for Components {
    fn decode<'a>(&self, _: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let tag = converted(input);
        decode_patch(&Stored, &tag)
            .detach()
            .map(move |_| Value::Nbt(tag))
    }

    fn encode(&self, value: &Value) -> Tag {
        value.nbt().clone()
    }

    fn hash(&self, value: &Value) -> u32 {
        calcite_items::hashing::patch(value.nbt())
    }
}

pub struct ItemTemplate;

static ITEM_FIELDS: Schema = Schema::Record(&[
    required("id", &ITEM),
    defaulted("count", &COUNT, Preset::Int(1)),
    defaulted(
        "components",
        &Schema::Custom(&Components),
        Preset::Built(|| Value::Nbt(Tag::Compound(Compound::new()))),
    ),
]);

impl Custom for ItemTemplate {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let full = decode(decoding, &ITEM_FIELDS, input);
        either(full, || decode(decoding, &ITEM, input)).map(|found| match found {
            Either::Left(value) => value,
            Either::Right(item) => Value::Record(vec![
                Some(item),
                Some(Value::Int(1)),
                Some(Value::Nbt(Tag::Compound(Compound::new()))),
            ]),
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        encode(&ITEM_FIELDS, value)
    }

    fn hash(&self, value: &Value) -> u32 {
        hash(&ITEM_FIELDS, value)
    }
}

static PLAIN_FIELDS: Schema = Schema::Record(&[
    required("contents", &Schema::Text),
    defaulted("width", &WIDTH, Preset::Int(200)),
]);

pub struct PlainMessage;

impl Custom for PlainMessage {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let full = decode(decoding, &PLAIN_FIELDS, input);
        either(full, || decode(decoding, &Schema::Text, input)).map(|found| match found {
            Either::Left(value) => value,
            Either::Right(text) => Value::Record(vec![Some(text), Some(Value::Int(200))]),
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        encode(&PLAIN_FIELDS, value)
    }

    fn hash(&self, value: &Value) -> u32 {
        hash(&PLAIN_FIELDS, value)
    }
}

static BODY: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:dialog_body_type"),
    cases: &[
        case(
            "minecraft:item",
            &Schema::Record(&[
                required("item", &Schema::Custom(&ItemTemplate)),
                optional("description", &Schema::Custom(&PlainMessage)),
                defaulted("show_decorations", &Schema::Bool, Preset::Bool(true)),
                defaulted("show_tooltip", &Schema::Bool, Preset::Bool(true)),
                defaulted("width", &ITEM_SIDE, Preset::Int(16)),
                defaulted("height", &ITEM_SIDE, Preset::Int(16)),
            ]),
        ),
        case("minecraft:plain_message", &PLAIN_FIELDS),
    ],
});
static BODIES: Schema = Schema::Compact(&BODY);

fn range_check(value: &Value) -> Option<String> {
    let (start, end) = (
        f64::from(value.at(0).float()),
        f64::from(value.at(1).float()),
    );
    let initial = f64::from(value.field(2)?.float());
    let (min, max) = (start.min(end), start.max(end));
    let shown = calcite_java::double_to_string;
    (initial < min || initial > max).then(|| {
        format!(
            "Initial value {} is outside of range [{}, {}]",
            shown(initial),
            shown(min),
            shown(max)
        )
    })
}

fn options_check(value: &Value) -> Option<String> {
    let initial = value
        .at(1)
        .items()
        .iter()
        .filter(|entry| entry.at(2).boolean())
        .count();
    (initial > 1).then(|| "Multiple initial values".to_owned())
}

fn text_check(value: &Value) -> Option<String> {
    let initial = value.at(3).text().encode_utf16().count();
    (initial > value.at(4).int() as usize)
        .then(|| "Default text length exceeds allowed size".to_owned())
}

static OPTION_FIELDS: Schema = Schema::Record(&[
    required("id", &Schema::String),
    optional("display", &Schema::Text),
    defaulted("initial", &Schema::Bool, Preset::Bool(false)),
]);

pub struct OptionEntry;

impl Custom for OptionEntry {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let full = decode(decoding, &OPTION_FIELDS, input);
        either(full, || json::string(input).map(str::to_owned)).map(|found| match found {
            Either::Left(value) => value,
            Either::Right(id) => Value::Record(vec![
                Some(Value::String(id)),
                None,
                Some(Value::Bool(false)),
            ]),
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        encode(&OPTION_FIELDS, value)
    }

    fn hash(&self, value: &Value) -> u32 {
        hash(&OPTION_FIELDS, value)
    }
}

static OPTIONS: Schema = non_empty_list(&Schema::Custom(&OptionEntry));
static MULTILINE: Schema = Schema::Record(&[
    optional("max_lines", &POSITIVE_INT),
    optional("height", &TEXT_HEIGHT),
]);
static RANGE: Schema = Schema::Custom(&Checked {
    fields: &[
        required("start", &FLOAT),
        required("end", &FLOAT),
        optional("initial", &FLOAT),
        optional("step", &POSITIVE_FLOAT),
    ],
    check: range_check,
});

static CONTROL: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:input_control_type"),
    cases: &[
        case(
            "minecraft:boolean",
            &Schema::Record(&[
                required("label", &Schema::Text),
                defaulted("initial", &Schema::Bool, Preset::Bool(false)),
                defaulted("on_true", &Schema::String, Preset::Str("true")),
                defaulted("on_false", &Schema::String, Preset::Str("false")),
            ]),
        ),
        case(
            "minecraft:number_range",
            &Schema::Record(&[
                defaulted("width", &WIDTH, Preset::Int(200)),
                required("label", &Schema::Text),
                defaulted(
                    "label_format",
                    &Schema::String,
                    Preset::Str("options.generic_value"),
                ),
                inline(&RANGE),
            ]),
        ),
        case(
            "minecraft:single_option",
            &Schema::Custom(&Checked {
                fields: &[
                    defaulted("width", &WIDTH, Preset::Int(200)),
                    required("options", &OPTIONS),
                    required("label", &Schema::Text),
                    defaulted("label_visible", &Schema::Bool, Preset::Bool(true)),
                ],
                check: options_check,
            }),
        ),
        case(
            "minecraft:text",
            &Schema::Custom(&Checked {
                fields: &[
                    defaulted("width", &WIDTH, Preset::Int(200)),
                    required("label", &Schema::Text),
                    defaulted("label_visible", &Schema::Bool, Preset::Bool(true)),
                    defaulted("initial", &Schema::String, Preset::Str("")),
                    defaulted("max_length", &POSITIVE_INT, Preset::Int(32)),
                    optional("multiline", &MULTILINE),
                ],
                check: text_check,
            }),
        ),
    ],
});
static INPUT: Schema = Schema::Record(&[
    required("key", &Schema::Custom(&VariableName)),
    inline(&CONTROL),
]);
static INPUTS: Schema = crate::schema::list(&INPUT);

static ACTION: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:dialog_action_type"),
    cases: &[
        case(
            "minecraft:open_url",
            &Schema::Record(&[required("url", &URL)]),
        ),
        case(
            "minecraft:run_command",
            &Schema::Record(&[required("command", &CHAT_STRING)]),
        ),
        case(
            "minecraft:suggest_command",
            &Schema::Record(&[required("command", &CHAT_STRING)]),
        ),
        case(
            "minecraft:show_dialog",
            &Schema::Record(&[required("dialog", &DIALOG)]),
        ),
        case(
            "minecraft:change_page",
            &Schema::Record(&[required("page", &POSITIVE_INT)]),
        ),
        case(
            "minecraft:copy_to_clipboard",
            &Schema::Record(&[required("value", &Schema::String)]),
        ),
        case(
            "minecraft:custom",
            &Schema::Record(&[
                required("id", &Schema::Identifier),
                optional("payload", &Schema::Custom(&Payload)),
            ]),
        ),
        case(
            "minecraft:dynamic/run_command",
            &Schema::Record(&[required("template", &TEMPLATE)]),
        ),
        case(
            "minecraft:dynamic/custom",
            &Schema::Record(&[
                required("id", &Schema::Identifier),
                optional("additions", &Schema::Custom(&Payload)),
            ]),
        ),
    ],
});

static BUTTON_DATA: Schema = Schema::Record(&[
    required("label", &Schema::Text),
    optional("tooltip", &Schema::Text),
    defaulted("width", &WIDTH, Preset::Int(150)),
]);
static BUTTON: Schema = Schema::Record(&[inline(&BUTTON_DATA), optional("action", &ACTION)]);
static BUTTONS: Schema = non_empty_list(&BUTTON);
const OK_BUTTON: Preset = Preset::Built(|| {
    let mut ok = Compound::new();
    ok.insert("translate".to_owned(), Tag::String("gui.ok".to_owned()));
    let data = Value::Record(vec![
        Some(Value::Text(Tag::Compound(ok))),
        None,
        Some(Value::Int(150)),
    ]);
    Value::Record(vec![Some(data), None])
});
const DIALOG_ACTIONS: Schema = Schema::Enum(&["close", "none", "wait_for_response"]);

fn pause_check(value: &Value) -> Option<String> {
    let unpauses = matches!(value.at(4).text(), "close" | "wait_for_response");
    (value.at(3).boolean() && !unpauses).then(|| "Dialogs that pause the game must use after_action values that unpause it after user action!".to_owned())
}

static COMMON: Schema = Schema::Custom(&Checked {
    fields: &[
        required("title", &Schema::Text),
        optional("external_title", &Schema::Text),
        defaulted("can_close_with_escape", &Schema::Bool, Preset::Bool(true)),
        defaulted("pause", &Schema::Bool, Preset::Bool(true)),
        defaulted("after_action", &DIALOG_ACTIONS, Preset::Str("close")),
        defaulted("body", &BODIES, Preset::EmptyList),
        defaulted("inputs", &INPUTS, Preset::EmptyList),
    ],
    check: pause_check,
});
const COLUMNS: Field = defaulted("columns", &POSITIVE_INT, Preset::Int(2));

pub static DIALOG_DIRECT: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:dialog_type"),
    cases: &[
        case(
            "minecraft:notice",
            &Schema::Record(&[inline(&COMMON), defaulted("action", &BUTTON, OK_BUTTON)]),
        ),
        case(
            "minecraft:server_links",
            &Schema::Record(&[
                inline(&COMMON),
                optional("exit_action", &BUTTON),
                COLUMNS,
                defaulted("button_width", &WIDTH, Preset::Int(150)),
            ]),
        ),
        case(
            "minecraft:dialog_list",
            &Schema::Record(&[
                inline(&COMMON),
                required("dialogs", &DIALOG_LIST),
                optional("exit_action", &BUTTON),
                COLUMNS,
                defaulted("button_width", &WIDTH, Preset::Int(150)),
            ]),
        ),
        case(
            "minecraft:multi_action",
            &Schema::Record(&[
                inline(&COMMON),
                required("actions", &BUTTONS),
                optional("exit_action", &BUTTON),
                COLUMNS,
            ]),
        ),
        case(
            "minecraft:confirmation",
            &Schema::Record(&[
                inline(&COMMON),
                required("yes", &BUTTON),
                required("no", &BUTTON),
            ]),
        ),
    ],
});
