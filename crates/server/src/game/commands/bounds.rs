use std::cmp::Ordering;

use calcite_brigadier::{BuiltIn, StringReader, SyntaxError};

use super::message::{CommandError, Message, failure_at};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds<T> {
    pub min: Option<T>,
    pub max: Option<T>,
}

impl Bounds<f64> {
    pub fn matches(&self, value: f64) -> bool {
        if self.min.is_some_and(|min| min > value) {
            return false;
        }
        self.max
            .is_none_or(|max| max.partial_cmp(&value) != Some(Ordering::Less))
    }

    pub fn matches_squared(&self, value: f64) -> bool {
        let square = |bound: f64| bound * bound;
        Bounds {
            min: self.min.map(square),
            max: self.max.map(square),
        }
        .matches(value)
    }

    pub fn is_negative(&self) -> bool {
        self.min.is_some_and(|min| min < 0.0) || self.max.is_some_and(|max| max < 0.0)
    }
}

impl Bounds<i32> {
    pub fn matches(&self, value: i32) -> bool {
        if self.min.is_some_and(|min| min > value) {
            return false;
        }
        self.max.is_none_or(|max| max >= value)
    }

    pub fn is_negative(&self) -> bool {
        self.min.is_some_and(|min| min < 0) || self.max.is_some_and(|max| max < 0)
    }
}

pub fn doubles(reader: &mut StringReader) -> Result<Bounds<f64>, CommandError> {
    let start = reader.cursor();
    let bounds = read(
        reader,
        |text| text.parse().ok(),
        |value| BuiltIn::InvalidDouble { value },
    )?;
    unswapped(reader, start, bounds, f64::total_cmp)
}

pub fn ints(reader: &mut StringReader) -> Result<Bounds<i32>, CommandError> {
    let start = reader.cursor();
    let bounds = read(
        reader,
        |text| text.parse().ok(),
        |value| BuiltIn::InvalidInt { value },
    )?;
    unswapped(reader, start, bounds, i32::cmp)
}

pub fn float_degrees(reader: &mut StringReader) -> Result<Bounds<f32>, CommandError> {
    read(
        reader,
        |text| text.parse().ok(),
        |value| BuiltIn::InvalidFloat { value },
    )
}

fn unswapped<T>(
    reader: &mut StringReader,
    start: usize,
    bounds: Bounds<T>,
    compare: fn(&T, &T) -> Ordering,
) -> Result<Bounds<T>, CommandError> {
    if let (Some(min), Some(max)) = (&bounds.min, &bounds.max)
        && compare(min, max) == Ordering::Greater
    {
        reader.set_cursor(start);
        return Err(failure_at("argument.range.swapped", Vec::new(), reader));
    }
    Ok(bounds)
}

fn read<T: Copy>(
    reader: &mut StringReader,
    convert: fn(&str) -> Option<T>,
    invalid: fn(String) -> BuiltIn,
) -> Result<Bounds<T>, CommandError> {
    if !reader.can_read() {
        return Err(failure_at("argument.range.empty", Vec::new(), reader));
    }
    let start = reader.cursor();
    read_range(reader, convert, invalid).map_err(|mut error| {
        reader.set_cursor(start);
        if let Some(context) = &mut error.context {
            context.cursor = start;
        }
        error
    })
}

fn read_range<T: Copy>(
    reader: &mut StringReader,
    convert: fn(&str) -> Option<T>,
    invalid: fn(String) -> BuiltIn,
) -> Result<Bounds<T>, CommandError> {
    let min = read_number(reader, convert, invalid)?;
    let max =
        if reader.can_read_units(2) && reader.peek() == Some('.') && reader.peek_at(1) == Some('.')
        {
            reader.skip();
            reader.skip();
            read_number(reader, convert, invalid)?
        } else {
            min
        };
    if min.is_none() && max.is_none() {
        return Err(failure_at("argument.range.empty", Vec::new(), reader));
    }
    Ok(Bounds { min, max })
}

fn read_number<T>(
    reader: &mut StringReader,
    convert: fn(&str) -> Option<T>,
    invalid: fn(String) -> BuiltIn,
) -> Result<Option<T>, CommandError> {
    let start = reader.cursor();
    while reader.can_read() && allowed(reader) {
        reader.skip();
    }
    let number = &reader.string()[start..reader.cursor()];
    if number.is_empty() {
        return Ok(None);
    }
    match convert(number) {
        Some(value) => Ok(Some(value)),
        None => Err(SyntaxError::at(
            Message::from(invalid(number.to_owned())),
            reader,
        )),
    }
}

fn allowed(reader: &StringReader) -> bool {
    match reader.peek() {
        Some(c) if c.is_ascii_digit() || c == '-' => true,
        Some('.') => !reader.can_read_units(2) || reader.peek_at(1) != Some('.'),
        _ => false,
    }
}
