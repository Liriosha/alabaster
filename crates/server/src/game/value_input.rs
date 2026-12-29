use calcite_codec::DataResult;
use calcite_nbt::{Compound, Tag};

use super::Problems;
use calcite_world::load_problems::list_problem;

const COMPOUND: &str = "COMPOUND";
const LIST: &str = "LIST";
const STRING: &str = "STRING";

pub struct Input<'t, 'p> {
    pub tag: &'t Compound,
    pub problems: &'p mut Problems,
    written: Option<&'t str>,
}

impl<'t> Input<'t, '_> {
    pub fn new<'p>(tag: &'t Compound, problems: &'p mut Problems) -> Input<'t, 'p> {
        Input {
            tag,
            problems,
            written: None,
        }
    }

    pub fn beside<'p>(
        tag: &'t Compound,
        problems: &'p mut Problems,
        written: &'t str,
    ) -> Input<'t, 'p> {
        Input {
            tag,
            problems,
            written: Some(written),
        }
    }

    fn keeps(&self, name: &str) -> bool {
        self.written.is_some_and(|written| written != name)
    }

    pub fn int_kept(&mut self, name: &str, default: i32, kept: Option<i32>) -> i32 {
        if self.keeps(name) {
            kept.unwrap_or(default)
        } else {
            self.int_or(name, default)
        }
    }

    pub fn short_kept(&mut self, name: &str, default: i16, kept: i16) -> i16 {
        if self.keeps(name) {
            kept
        } else {
            self.short_or(name, default)
        }
    }

    pub fn boolean_kept(&mut self, name: &str, default: bool, kept: bool) -> bool {
        if self.keeps(name) {
            kept
        } else {
            self.boolean_or(name, default)
        }
    }

    pub fn float_kept(&mut self, name: &str, default: f32, kept: f32) -> f32 {
        if self.keeps(name) {
            kept
        } else {
            self.float_or(name, default)
        }
    }

    pub fn double_kept(&mut self, name: &str, default: f64, kept: f64) -> f64 {
        if self.keeps(name) {
            kept
        } else {
            self.double_or(name, default)
        }
    }

    pub fn read_kept<T>(
        &mut self,
        name: &str,
        decode: impl FnOnce(&'t Tag) -> DataResult<'t, T>,
        kept: Option<T>,
    ) -> Option<T> {
        if self.keeps(name) {
            kept
        } else {
            self.read(name, decode)
        }
    }

    pub fn numeric(&mut self, name: &str) -> Option<&'t Tag> {
        let value = self.tag.get(name)?;
        if value.double_value().is_some() {
            return Some(value);
        }
        self.problems.report(format!(
            "Expected field '{name}' to contain number, but got {}",
            value.type_name()
        ));
        None
    }

    pub fn int(&mut self, name: &str) -> Option<i32> {
        self.numeric(name).and_then(Tag::int_value)
    }

    pub fn int_or(&mut self, name: &str, default: i32) -> i32 {
        self.int(name).unwrap_or(default)
    }

    pub fn short_or(&mut self, name: &str, default: i16) -> i16 {
        self.int(name).map_or(default, |value| value as i16)
    }

    pub fn byte_or(&mut self, name: &str, default: i8) -> i8 {
        self.numeric(name)
            .and_then(Tag::byte_value)
            .unwrap_or(default)
    }

    pub fn boolean_or(&mut self, name: &str, default: bool) -> bool {
        self.numeric(name)
            .and_then(Tag::byte_value)
            .map_or(default, |value| value != 0)
    }

    pub fn long_or(&mut self, name: &str, default: i64) -> i64 {
        self.numeric(name)
            .and_then(Tag::long_value)
            .unwrap_or(default)
    }

    pub fn float_or(&mut self, name: &str, default: f32) -> f32 {
        self.numeric(name)
            .and_then(Tag::float_value)
            .unwrap_or(default)
    }

    pub fn double_or(&mut self, name: &str, default: f64) -> f64 {
        self.numeric(name)
            .and_then(Tag::double_value)
            .unwrap_or(default)
    }

    pub fn typed(&mut self, name: &str, expected: &'static str) -> Option<&'t Tag> {
        let value = self.tag.get(name)?;
        if value.type_name() == expected {
            return Some(value);
        }
        self.problems.report(format!(
            "Expected field '{name}' to contain value of type {expected}, but got {}",
            value.type_name()
        ));
        None
    }

    pub fn string(&mut self, name: &str) -> Option<&'t str> {
        match self.typed(name, STRING)? {
            Tag::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn compound(&mut self, name: &str) -> Option<&'t Compound> {
        match self.typed(name, COMPOUND)? {
            Tag::Compound(compound) => Some(compound),
            _ => None,
        }
    }

    pub fn read<T>(
        &mut self,
        name: &str,
        decode: impl FnOnce(&'t Tag) -> DataResult<'t, T>,
    ) -> Option<T> {
        let value = self.tag.get(name)?;
        self.problems.read(name, value, decode(value))
    }

    pub fn list<T>(
        &mut self,
        name: &str,
        mut decode: impl FnMut(&'t Tag) -> DataResult<'t, T>,
    ) -> Vec<T> {
        let Some(Tag::List(list)) = self.typed(name, LIST) else {
            return Vec::new();
        };
        let mut values = Vec::new();
        for (index, element) in list.iter().enumerate() {
            match decode(element) {
                DataResult::Success(value) => values.push(value),
                DataResult::Error(message, partial) => {
                    self.problems
                        .report(list_problem(name, index, element, &message.render()));
                    values.extend(partial);
                }
            }
        }
        values
    }

    pub fn child<T>(&mut self, name: &str, run: impl FnOnce(&mut Input<'t, '_>) -> T) -> Option<T> {
        let child = self.compound(name)?;
        Some(self.problems.within(format!(".{name}"), |problems| {
            run(&mut Input::new(child, problems))
        }))
    }

    pub fn children(&mut self, name: &str) -> Vec<(usize, &'t Compound)> {
        let Some(Tag::List(list)) = self.typed(name, LIST) else {
            return Vec::new();
        };
        let mut children = Vec::new();
        for (index, element) in list.iter().enumerate() {
            match element {
                Tag::Compound(child) => children.push((index, child)),
                other => self.problems.report(format!(
                    "Expected list '{name}' to contain at index {index} value of type {COMPOUND}, but got {}",
                    other.type_name()
                )),
            }
        }
        children
    }

    pub fn each_child(&mut self, name: &str, mut run: impl FnMut(&mut Input<'t, '_>, usize)) {
        for (index, child) in self.children(name) {
            self.problems
                .within(format!(".{name}[{index}]"), |problems| {
                    run(&mut Input::new(child, problems), index)
                });
        }
    }
}
