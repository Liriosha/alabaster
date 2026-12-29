use std::cmp::Ordering;

use calcite_nbt::Tag;

use crate::schema::FloatRange;

pub fn int(tag: &Tag) -> Option<i32> {
    Some(match *tag {
        Tag::Byte(value) => i32::from(value),
        Tag::Short(value) => i32::from(value),
        Tag::Int(value) => value,
        Tag::Long(value) => value as i32,
        Tag::Float(value) => value as i32,
        Tag::Double(value) => value as i32,
        _ => return None,
    })
}

pub fn long(tag: &Tag) -> Option<i64> {
    Some(match *tag {
        Tag::Byte(value) => i64::from(value),
        Tag::Short(value) => i64::from(value),
        Tag::Int(value) => i64::from(value),
        Tag::Long(value) => value,
        Tag::Float(value) => value as i64,
        Tag::Double(value) => value as i64,
        _ => return None,
    })
}

pub fn byte(tag: &Tag) -> Option<i8> {
    match *tag {
        Tag::Long(value) => Some(value as i8),
        _ => int(tag).map(|value| value as i8),
    }
}

pub fn double(tag: &Tag) -> Option<f64> {
    Some(match *tag {
        Tag::Byte(value) => f64::from(value),
        Tag::Short(value) => f64::from(value),
        Tag::Int(value) => f64::from(value),
        Tag::Long(value) => value as f64,
        Tag::Float(value) => f64::from(value),
        Tag::Double(value) => value,
        _ => return None,
    })
}

pub fn in_range(value: f32, range: &FloatRange) -> bool {
    let above = java_compare(value, range.min);
    let lower_ok = if range.exclusive {
        above == Ordering::Greater
    } else {
        above != Ordering::Less
    };
    lower_ok && java_compare(value, range.max) != Ordering::Greater
}

fn java_compare(left: f32, right: f32) -> Ordering {
    if left < right {
        return Ordering::Less;
    }
    if left > right {
        return Ordering::Greater;
    }
    let bits = |value: f32| {
        if value.is_nan() {
            0x7FC0_0000
        } else {
            value.to_bits() as i32
        }
    };
    bits(left).cmp(&bits(right))
}
