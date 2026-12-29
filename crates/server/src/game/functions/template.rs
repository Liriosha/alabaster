use calcite_java::character::is_letter_or_digit;

use super::Thrown;
use super::parse::check_length;

const MARKER: char = '$';
const OPEN: char = '(';
const CLOSE: char = ')';
const UNDERSCORE: u16 = b'_' as u16;

#[derive(Debug)]
pub struct StringTemplate {
    segments: Vec<String>,
    pub variables: Vec<String>,
}

impl StringTemplate {
    pub fn parse(input: &str) -> Result<StringTemplate, String> {
        let mut segments = Vec::new();
        let mut variables = Vec::new();
        let mut start = 0;
        let mut index = input.find(MARKER);
        while let Some(at) = index {
            if at + 1 < input.len() && input[at + 1..].starts_with(OPEN) {
                segments.push(input[start..at].to_owned());
                let end = input[at + 1..]
                    .find(CLOSE)
                    .map(|offset| at + 1 + offset)
                    .ok_or_else(|| "Unterminated macro variable".to_owned())?;
                let variable = &input[at + 2..end];
                if !variable
                    .encode_utf16()
                    .all(|unit| is_letter_or_digit(unit) || unit == UNDERSCORE)
                {
                    return Err(format!("Invalid macro variable name '{variable}'"));
                }
                variables.push(variable.to_owned());
                start = end + 1;
                index = input[start..].find(MARKER).map(|offset| start + offset);
            } else {
                index = input[at + 1..].find(MARKER).map(|offset| at + 1 + offset);
            }
        }
        if start == 0 {
            return Err("No variables in macro".to_owned());
        }
        if start != input.len() {
            segments.push(input[start..].to_owned());
        }
        Ok(StringTemplate {
            segments,
            variables,
        })
    }

    pub fn substitute(&self, arguments: &[&str]) -> Result<String, Thrown> {
        let mut out = String::new();
        for (segment, argument) in self.segments.iter().zip(arguments) {
            out.push_str(segment);
            out.push_str(argument);
            check_length(&out)?;
        }
        if self.segments.len() > self.variables.len() {
            out.push_str(self.segments.last().expect("a template has segments"));
        }
        check_length(&out)?;
        Ok(out)
    }
}
