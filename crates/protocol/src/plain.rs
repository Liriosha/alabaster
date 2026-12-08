use calcite_data::translation;
use calcite_nbt::{Compound, Tag};

enum Part<'a> {
    Text(&'a str),
    Argument(usize),
}

const DEFAULT_NAMESPACE: &str = "minecraft";
const DEFAULT_ATLAS: &str = "minecraft:blocks";
const DEFAULT_ATLAS_PATH: &str = "blocks";

pub fn plain_text(component: &Tag) -> String {
    let mut out = String::new();
    push_component(component, &mut out);
    out
}

fn push_component(component: &Tag, out: &mut String) {
    match component {
        Tag::String(text) => out.push_str(text),
        Tag::List(parts) => {
            for part in parts {
                push_component(part, out);
            }
        }
        Tag::Compound(fields) => {
            match (fields.get("text"), fields.get("translate")) {
                (Some(Tag::String(text)), _) => out.push_str(text),
                (_, Some(Tag::String(key))) => push_translated(key, fields, out),
                _ if fields.get("player").is_some() || fields.get("sprite").is_some() => {
                    push_object(fields, out)
                }
                _ => {}
            }
            if let Some(Tag::List(extra)) = fields.get("extra") {
                for sibling in extra {
                    push_component(sibling, out);
                }
            }
        }
        other => push_primitive(other, out),
    }
}

fn push_object(fields: &Compound, out: &mut String) {
    if let Some(fallback) = fields.get("fallback") {
        push_component(fallback, out);
        return;
    }
    match (fields.get("player"), fields.get("sprite")) {
        (Some(player), _) => match player_name(player) {
            Some(name) => out.push_str(&format!("[{name} head]")),
            None => out.push_str("[unknown player head]"),
        },
        (_, Some(Tag::String(sprite))) => {
            let sprite = short_name(sprite);
            match fields.get("atlas") {
                Some(Tag::String(atlas)) if !is_default_atlas(atlas) => {
                    out.push_str(&format!("[{sprite}@{}]", short_name(atlas)))
                }
                _ => out.push_str(&format!("[{sprite}]")),
            }
        }
        _ => {}
    }
}

fn player_name(player: &Tag) -> Option<&str> {
    match player {
        Tag::String(name) => Some(name),
        Tag::Compound(profile) => match profile.get("name") {
            Some(Tag::String(name)) => Some(name),
            _ => None,
        },
        _ => None,
    }
}

fn short_name(id: &str) -> &str {
    match id.split_once(':') {
        Some((DEFAULT_NAMESPACE, path)) => path,
        Some(_) => id,
        None => id,
    }
}

fn is_default_atlas(atlas: &str) -> bool {
    atlas == DEFAULT_ATLAS || atlas == DEFAULT_ATLAS_PATH
}

fn push_translated(key: &str, fields: &Compound, out: &mut String) {
    let fallback = match fields.get("fallback") {
        Some(Tag::String(fallback)) => Some(fallback.as_str()),
        _ => None,
    };
    let template = translation(key).or(fallback).unwrap_or(key);
    let arguments = match fields.get("with") {
        Some(Tag::List(arguments)) => arguments.as_slice(),
        _ => &[],
    };
    let Some(parts) = decompose(template, arguments.len()) else {
        out.push_str(template);
        return;
    };
    for part in parts {
        match part {
            Part::Text(text) => out.push_str(text),
            Part::Argument(index) => push_component(&arguments[index], out),
        }
    }
}

fn push_primitive(value: &Tag, out: &mut String) {
    match value {
        Tag::Byte(value) => out.push_str(&value.to_string()),
        Tag::Short(value) => out.push_str(&value.to_string()),
        Tag::Int(value) => out.push_str(&value.to_string()),
        Tag::Long(value) => out.push_str(&value.to_string()),
        Tag::Double(value) => out.push_str(&calcite_java::double_to_string(*value)),
        Tag::Float(value) => out.push_str(&calcite_java::float_to_string(*value)),
        _ => {}
    }
}

fn decompose(template: &str, argument_count: usize) -> Option<Vec<Part<'_>>> {
    let bytes = template.as_bytes();
    let mut parts = Vec::new();
    let mut next_argument = 0;
    let mut current = 0;
    while let Some((start, end, position, kind)) = find_format(bytes, current) {
        if start > current {
            parts.push(Part::Text(plain_segment(&template[current..start])?));
        }
        if kind == Some(b'%') && end - start == 2 {
            parts.push(Part::Text("%"));
        } else {
            if kind != Some(b's') {
                return None;
            }
            let index = match position {
                Some(digits) => digits.parse::<i32>().ok()?.checked_sub(1)?,
                None => {
                    next_argument += 1;
                    next_argument - 1
                }
            };
            let index = usize::try_from(index)
                .ok()
                .filter(|index| *index < argument_count)?;
            parts.push(Part::Argument(index));
        }
        current = end;
    }
    if current < template.len() {
        parts.push(Part::Text(plain_segment(&template[current..])?));
    }
    Some(parts)
}

fn plain_segment(text: &str) -> Option<&str> {
    (!text.contains('%')).then_some(text)
}

fn find_format(bytes: &[u8], from: usize) -> Option<(usize, usize, Option<&str>, Option<u8>)> {
    let mut start = from;
    while start < bytes.len() {
        if bytes[start] == b'%' {
            let digits_end = (start + 1..bytes.len())
                .find(|&index| !bytes[index].is_ascii_digit())
                .unwrap_or(bytes.len());
            let positioned = digits_end > start + 1 && bytes.get(digits_end) == Some(&b'$');
            let (type_at, position) = if positioned {
                let digits = std::str::from_utf8(&bytes[start + 1..digits_end]).ok();
                (digits_end + 1, digits)
            } else {
                (start + 1, None)
            };
            match bytes.get(type_at) {
                Some(&kind) if kind.is_ascii_alphabetic() || kind == b'%' => {
                    return Some((start, type_at + 1, position, Some(kind)));
                }
                None => return Some((start, type_at, position, None)),
                Some(_) => {}
            }
        }
        start += 1;
    }
    None
}
