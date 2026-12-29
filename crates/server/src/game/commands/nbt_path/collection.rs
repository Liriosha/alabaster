use std::borrow::Cow;

use calcite_nbt::Tag;

use super::Slot;

pub struct OutOfBounds;

pub fn len(tag: &Tag) -> Option<usize> {
    match tag {
        Tag::List(values) => Some(values.len()),
        Tag::ByteArray(values) => Some(values.len()),
        Tag::IntArray(values) => Some(values.len()),
        Tag::LongArray(values) => Some(values.len()),
        _ => None,
    }
}

pub fn actual_index(index: i32, size: usize) -> Option<usize> {
    let actual = if index < 0 {
        size as i64 + i64::from(index)
    } else {
        i64::from(index)
    };
    usize::try_from(actual).ok().filter(|actual| *actual < size)
}

pub fn element(tag: &Tag, index: usize) -> Option<Cow<'_, Tag>> {
    Some(match tag {
        Tag::List(values) => Cow::Borrowed(values.get(index)?),
        Tag::ByteArray(values) => Cow::Owned(Tag::Byte(*values.get(index)?)),
        Tag::IntArray(values) => Cow::Owned(Tag::Int(*values.get(index)?)),
        Tag::LongArray(values) => Cow::Owned(Tag::Long(*values.get(index)?)),
        _ => return None,
    })
}

pub fn elements(tag: &Tag) -> Vec<Cow<'_, Tag>> {
    (0..len(tag).unwrap_or(0))
        .filter_map(|index| element(tag, index))
        .collect()
}

pub fn slot(tag: &mut Tag, index: usize) -> Option<Slot<'_>> {
    match tag {
        Tag::List(values) => values.get_mut(index).map(Slot::Live),
        other => element(other, index).map(|value| Slot::Copy(value.into_owned())),
    }
}

pub fn slots<'t>(tag: &'t mut Tag, out: &mut Vec<Slot<'t>>) {
    match tag {
        Tag::List(values) => out.extend(values.iter_mut().map(Slot::Live)),
        other => out.extend(
            elements(other)
                .into_iter()
                .map(|value| Slot::Copy(value.into_owned())),
        ),
    }
}

pub fn set(tag: &mut Tag, index: usize, value: Tag) -> bool {
    match tag {
        Tag::List(values) => values[index] = value,
        Tag::ByteArray(values) => match value.byte_value() {
            Some(number) => values[index] = number,
            None => return false,
        },
        Tag::IntArray(values) => match value.int_value() {
            Some(number) => values[index] = number,
            None => return false,
        },
        Tag::LongArray(values) => match value.long_value() {
            Some(number) => values[index] = number,
            None => return false,
        },
        _ => return false,
    }
    true
}

pub fn add(tag: &mut Tag, index: i64, value: Tag) -> Result<bool, OutOfBounds> {
    match tag {
        Tag::List(values) => insert(values, index, value),
        Tag::ByteArray(values) => value
            .byte_value()
            .map_or(Ok(false), |number| insert(values, index, number)),
        Tag::IntArray(values) => value
            .int_value()
            .map_or(Ok(false), |number| insert(values, index, number)),
        Tag::LongArray(values) => value
            .long_value()
            .map_or(Ok(false), |number| insert(values, index, number)),
        _ => Ok(false),
    }
}

fn insert<T>(values: &mut Vec<T>, index: i64, value: T) -> Result<bool, OutOfBounds> {
    let index = usize::try_from(index)
        .ok()
        .filter(|index| *index <= values.len())
        .ok_or(OutOfBounds)?;
    values.insert(index, value);
    Ok(true)
}

pub fn remove(tag: &mut Tag, index: usize) {
    match tag {
        Tag::List(values) => drop(values.remove(index)),
        Tag::ByteArray(values) => drop(values.remove(index)),
        Tag::IntArray(values) => drop(values.remove(index)),
        Tag::LongArray(values) => drop(values.remove(index)),
        _ => {}
    }
}

pub fn clear(tag: &mut Tag) {
    match tag {
        Tag::List(values) => values.clear(),
        Tag::ByteArray(values) => values.clear(),
        Tag::IntArray(values) => values.clear(),
        Tag::LongArray(values) => values.clear(),
        _ => {}
    }
}
