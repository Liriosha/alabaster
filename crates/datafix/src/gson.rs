use calcite_java::gson::push_string;
use calcite_java::json::{JsonElement, parse_lenient};
use calcite_nbt::Tag;

pub fn lenient_to_nbt(text: &str) -> Option<Tag> {
    match parse_lenient(text) {
        Ok(JsonElement::Null) | Err(_) => None,
        Ok(json) => Some(calcite_codec::json_nbt::convert(&json)),
    }
}

pub fn stable_string(tag: &Tag) -> String {
    stable_json(&calcite_codec::nbt_json::convert(tag))
}

pub fn stable_json(json: &JsonElement) -> String {
    let mut out = String::new();
    write_stable(&mut out, json);
    out
}

fn write_stable(out: &mut String, json: &JsonElement) {
    match json {
        JsonElement::Null => out.push_str("null"),
        JsonElement::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        JsonElement::Number(text) => out.push_str(text),
        JsonElement::String(text) => push_string(out, text, false),
        JsonElement::Array(elements) => {
            out.push('[');
            for (index, element) in elements.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_stable(out, element);
            }
            out.push(']');
        }
        JsonElement::Object(members) => {
            let mut sorted: Vec<&(String, JsonElement)> = members.iter().collect();
            sorted.sort_by(|(left, _), (right, _)| left.encode_utf16().cmp(right.encode_utf16()));
            out.push('{');
            for (index, (name, value)) in sorted.into_iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                push_string(out, name, false);
                out.push(':');
                write_stable(out, value);
            }
            out.push('}');
        }
    }
}

pub fn text_component_json(text: &str) -> String {
    stable_json(&JsonElement::Object(vec![(
        "text".to_owned(),
        JsonElement::String(text.to_owned()),
    )]))
}

pub fn rewrite_from_lenient(text: &str) -> String {
    if text.is_empty() || text == "null" {
        return text_component_json("");
    }
    if !matches!(
        (text.chars().next(), text.chars().last()),
        (Some('"'), Some('"')) | (Some('{'), Some('}')) | (Some('['), Some(']'))
    ) {
        return text_component_json(text);
    }
    match parse_lenient(text) {
        Ok(JsonElement::String(value) | JsonElement::Number(value)) => text_component_json(&value),
        Ok(JsonElement::Bool(value)) => text_component_json(if value { "true" } else { "false" }),
        Ok(json) => stable_json(&json),
        Err(_) => text_component_json(text),
    }
}
