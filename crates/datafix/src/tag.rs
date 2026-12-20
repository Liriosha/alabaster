use calcite_nbt::{Compound, Tag};

pub fn get<'a>(tag: &'a Tag, key: &str) -> Option<&'a Tag> {
    match tag {
        Tag::Compound(compound) => compound.get(key),
        _ => None,
    }
}

pub fn get_mut<'a>(tag: &'a mut Tag, key: &str) -> Option<&'a mut Tag> {
    match tag {
        Tag::Compound(compound) => compound.get_mut(key),
        _ => None,
    }
}

pub fn text(tag: Option<&Tag>) -> Option<&str> {
    match tag {
        Some(Tag::String(text)) => Some(text),
        _ => None,
    }
}

pub fn set(tag: &mut Tag, key: &str, value: Tag) {
    if let Tag::Compound(compound) = tag {
        compound.insert(key.to_owned(), value);
    }
}

pub fn remove(tag: &mut Tag, key: &str) -> Option<Tag> {
    match tag {
        Tag::Compound(compound) => compound.remove(key),
        _ => None,
    }
}

pub fn string(text: &str) -> Tag {
    Tag::String(text.to_owned())
}

pub fn compound<const N: usize>(entries: [(&str, Tag); N]) -> Tag {
    Tag::Compound(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect::<Compound>(),
    )
}

pub fn is_number(tag: &Tag) -> bool {
    matches!(
        tag,
        Tag::Byte(_) | Tag::Short(_) | Tag::Int(_) | Tag::Long(_) | Tag::Float(_) | Tag::Double(_)
    )
}

pub fn rename_field(tag: &mut Tag, old: &str, new: &str) {
    if let Some(value) = remove(tag, old) {
        set(tag, new, value);
    }
}

pub fn update(tag: &mut Tag, key: &str, f: impl FnOnce(Tag) -> Tag) {
    if let Some(value) = get_mut(tag, key) {
        let old = std::mem::replace(value, Tag::Byte(0));
        *value = f(old);
    }
}

pub fn stream(tag: &Tag) -> Option<Vec<Tag>> {
    match tag {
        Tag::List(items) => Some(items.clone()),
        Tag::ByteArray(_) | Tag::IntArray(_) | Tag::LongArray(_) => {
            Some(crate::read::array_items(tag))
        }
        _ => None,
    }
}

pub fn as_double(tag: Option<&Tag>, default: f64) -> f64 {
    tag.and_then(Tag::double_value).unwrap_or(default)
}

pub fn as_string(tag: Option<&Tag>, default: &str) -> String {
    text(tag).unwrap_or(default).to_owned()
}

pub fn boolean(value: bool) -> Tag {
    Tag::Byte(value.into())
}

pub fn plain_translation_key(component: &Tag) -> Option<&str> {
    match component {
        Tag::Compound(fields) if fields.len() == 1 => text(fields.get("translate")),
        _ => None,
    }
}

pub fn fix_string_field(tag: &mut Tag, key: &str, fix: impl FnOnce(&str) -> String) {
    if let Some(Tag::String(value)) = get_mut(tag, key) {
        *value = fix(value);
    }
}

pub fn number_int(tag: Option<&Tag>, default: i32) -> i32 {
    match tag {
        Some(Tag::Byte(value)) => i32::from(*value),
        Some(Tag::Short(value)) => i32::from(*value),
        Some(Tag::Int(value)) => *value,
        Some(Tag::Long(value)) => *value as i32,
        Some(Tag::Float(value)) => *value as i32,
        Some(Tag::Double(value)) => *value as i32,
        _ => default,
    }
}

pub fn number_long(tag: Option<&Tag>, default: i64) -> i64 {
    match tag {
        Some(Tag::Byte(value)) => i64::from(*value),
        Some(Tag::Short(value)) => i64::from(*value),
        Some(Tag::Int(value)) => i64::from(*value),
        Some(Tag::Long(value)) => *value,
        Some(Tag::Float(value)) => *value as i64,
        Some(Tag::Double(value)) => *value as i64,
        _ => default,
    }
}

pub fn number_float(tag: Option<&Tag>, default: f32) -> f32 {
    tag.and_then(Tag::float_value).unwrap_or(default)
}

pub fn number_byte(tag: Option<&Tag>, default: i8) -> i8 {
    match tag {
        Some(Tag::Long(value)) => *value as i8,
        Some(other) if is_number(other) => number_int(Some(other), 0) as i8,
        _ => default,
    }
}

pub fn number_bool(tag: Option<&Tag>, default: bool) -> bool {
    tag.and_then(Tag::double_value)
        .map_or(default, |value| value != 0.0)
}

pub fn list_of(tag: Option<&Tag>) -> Vec<Tag> {
    tag.and_then(stream).unwrap_or_default()
}

pub fn rename_and_fix(tag: &mut Tag, old: &str, new: &str, fix: impl FnOnce(Tag) -> Tag) {
    if let Some(value) = remove(tag, old) {
        set(tag, new, fix(value));
    }
}

pub fn longs(tag: &Tag) -> Vec<i64> {
    match tag {
        Tag::LongArray(values) => values.clone(),
        _ => match stream(tag) {
            Some(items) if items.iter().all(is_number) => items
                .iter()
                .map(|item| number_long(Some(item), 0))
                .collect(),
            _ => Vec::new(),
        },
    }
}

pub fn ints(tag: Option<&Tag>) -> Vec<i32> {
    match tag {
        Some(Tag::IntArray(values)) => values.clone(),
        Some(other) => match stream(other) {
            Some(items) if items.iter().all(is_number) => {
                items.iter().map(|item| number_int(Some(item), 0)).collect()
            }
            _ => Vec::new(),
        },
        None => Vec::new(),
    }
}
