use calcite_nbt::Tag;

use crate::Problem;
use crate::state::{Hint, State};

const NUMBER_PARSE_FAILURE: &str = "snbt.parser.number_parse_failure";
const EXPECTED_NON_NEGATIVE_NUMBER: &str = "snbt.parser.expected_non_negative_number";
const EXPECTED_BINARY_NUMERAL: &str = "snbt.parser.expected_binary_numeral";
const EXPECTED_DECIMAL_NUMERAL: &str = "snbt.parser.expected_decimal_numeral";
const EXPECTED_HEX_NUMERAL: &str = "snbt.parser.expected_hex_numeral";
const UNDERSCORE_NOT_ALLOWED: &str = "snbt.parser.underscore_not_allowed";
const LEADING_ZERO_NOT_ALLOWED: &str = "snbt.parser.leading_zero_not_allowed";
const INFINITY_NOT_ALLOWED: &str = "snbt.parser.infinity_not_allowed";
const UNDERSCORE: char = '_';
const WIDTHS: [(&[char], Width); 4] = [
    (&['b', 'B'], Width::Byte),
    (&['s', 'S'], Width::Short),
    (&['i', 'I'], Width::Int),
    (&['l', 'L'], Width::Long),
];
const SIGNED_PREFIXES: [(&[char], bool); 2] = [(&['u', 'U'], false), (&['s', 'S'], true)];

pub fn can_start_number(c: char) -> bool {
    matches!(c, '+' | '-' | '.' | '0'..='9')
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    Byte,
    Short,
    Int,
    Long,
}

impl Width {
    pub fn tag(self, value: i64) -> Tag {
        match self {
            Width::Byte => Tag::Byte(value as i8),
            Width::Short => Tag::Short(value as i16),
            Width::Int => Tag::Int(value as i32),
            Width::Long => Tag::Long(value),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Base {
    Binary,
    Decimal,
    Hex,
}

#[derive(Debug, Clone, Copy, Default)]
struct Suffix {
    signed: Option<bool>,
    width: Option<Width>,
}

#[derive(Debug, Clone, Copy)]
pub struct IntegerLiteral<'a> {
    negative: bool,
    base: Base,
    digits: &'a str,
    suffix: Suffix,
}

impl IntegerLiteral<'_> {
    pub fn width(&self) -> Option<Width> {
        self.suffix.width
    }

    pub fn tag(&self) -> Result<Tag, Problem> {
        let width = self.suffix.width.unwrap_or(Width::Int);
        self.value(width).map(|value| width.tag(value))
    }

    pub fn value(&self, width: Width) -> Result<i64, Problem> {
        let signed = self
            .suffix
            .signed
            .unwrap_or(matches!(self.base, Base::Decimal));
        if !signed && self.negative {
            return Err(Problem::Plain(EXPECTED_NON_NEGATIVE_NUMBER));
        }
        let text = self.cleaned_digits();
        let radix = match self.base {
            Base::Binary => 2,
            Base::Decimal => 10,
            Base::Hex => 16,
        };
        let parsed =
            if signed {
                match width {
                    Width::Byte => java_small(&text, radix, i8::MIN.into(), i8::MAX.into()),
                    Width::Short => java_small(&text, radix, i16::MIN.into(), i16::MAX.into()),
                    Width::Int => java_int(&text, radix).map(i64::from),
                    Width::Long => java_long(&text, radix),
                }
            } else {
                match width {
                    Width::Byte => unsigned_small(&text, radix, u8::BITS)
                        .map(|value| i64::from(value as u8 as i8)),
                    Width::Short => unsigned_small(&text, radix, u16::BITS)
                        .map(|value| i64::from(value as u16 as i16)),
                    Width::Int => unsigned(&text, radix, u32::MAX.into(), "int")
                        .map(|value| i64::from(value as u32 as i32)),
                    Width::Long => unsigned(&text, radix, u64::MAX.into(), "long")
                        .map(|value| value as u64 as i64),
                }
            };
        parsed.map_err(|message| Problem::With(NUMBER_PARSE_FAILURE, message))
    }

    fn cleaned_digits(&self) -> String {
        let mut text = String::with_capacity(self.digits.len() + 1);
        if self.negative {
            text.push('-');
        }
        text.extend(self.digits.chars().filter(|c| *c != UNDERSCORE));
        text
    }
}

fn parse_radix(text: &str, radix: u32) -> Option<i128> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let mut value: i128 = 0;
    for c in digits.chars() {
        let digit = c.to_digit(radix)?;
        value = value.checked_mul(radix.into())?.checked_add(digit.into())?;
    }
    Some(if negative { -value } else { value })
}

fn for_input_string(text: &str, radix: u32) -> String {
    if radix == 10 {
        format!("For input string: \"{text}\"")
    } else {
        format!("For input string: \"{text}\" under radix {radix}")
    }
}

fn java_int(text: &str, radix: u32) -> Result<i32, String> {
    parse_radix(text, radix)
        .and_then(|value| i32::try_from(value).ok())
        .ok_or_else(|| for_input_string(text, radix))
}

fn java_long(text: &str, radix: u32) -> Result<i64, String> {
    parse_radix(text, radix)
        .and_then(|value| i64::try_from(value).ok())
        .ok_or_else(|| for_input_string(text, radix))
}

fn java_small(text: &str, radix: u32, min: i64, max: i64) -> Result<i64, String> {
    let value = i64::from(java_int(text, radix)?);
    if value < min || value > max {
        return Err(format!(
            "Value out of range. Value:\"{text}\" Radix:{radix}"
        ));
    }
    Ok(value)
}

fn unsigned_small(text: &str, radix: u32, bits: u32) -> Result<i32, String> {
    let value = java_int(text, radix)?;
    if value >> bits != 0 {
        return Err(format!("out of range: {value}"));
    }
    Ok(value)
}

fn unsigned(text: &str, radix: u32, max: i128, kind: &str) -> Result<i128, String> {
    parse_radix(text, radix)
        .filter(|value| *value <= max)
        .ok_or_else(|| format!("String value {text} exceeds range of unsigned {kind}."))
}

pub fn sign(state: &mut State) -> Option<bool> {
    if state.character(&['+']) {
        return Some(false);
    }
    if state.character(&['-']) {
        return Some(true);
    }
    None
}

fn numeral<'a>(
    state: &mut State<'a>,
    accepted: fn(char) -> bool,
    missing: &'static str,
) -> Option<&'a str> {
    let mark = state.cursor;
    state.skip_whitespace();
    let start = state.cursor;
    let rest = state.rest();
    let length = rest.find(|c: char| !accepted(c)).unwrap_or(rest.len());
    let digits = &rest[..length];
    state.cursor = mark;
    if digits.is_empty() {
        state.store(start, Hint::None, Problem::Plain(missing));
        return None;
    }
    if digits.starts_with(UNDERSCORE) || digits.ends_with(UNDERSCORE) {
        state.store(start, Hint::None, Problem::Plain(UNDERSCORE_NOT_ALLOWED));
        return None;
    }
    state.cursor = start + length;
    Some(digits)
}

pub fn decimal<'a>(state: &mut State<'a>) -> Option<&'a str> {
    numeral(
        state,
        |c| c.is_ascii_digit() || c == UNDERSCORE,
        EXPECTED_DECIMAL_NUMERAL,
    )
}

fn hex<'a>(state: &mut State<'a>) -> Option<&'a str> {
    numeral(
        state,
        |c| c.is_ascii_hexdigit() || c == UNDERSCORE,
        EXPECTED_HEX_NUMERAL,
    )
}

fn binary<'a>(state: &mut State<'a>) -> Option<&'a str> {
    numeral(
        state,
        |c| matches!(c, '0' | '1' | UNDERSCORE),
        EXPECTED_BINARY_NUMERAL,
    )
}

fn width(state: &mut State) -> Option<Width> {
    for (chars, width) in WIDTHS {
        if state.character(chars) {
            return Some(width);
        }
    }
    None
}

fn integer_suffix(state: &mut State) -> Option<Suffix> {
    let mark = state.cursor;
    for (chars, signed) in SIGNED_PREFIXES {
        if state.character(chars) {
            if let Some(width) = width(state) {
                return Some(Suffix {
                    signed: Some(signed),
                    width: Some(width),
                });
            }
            state.cursor = mark;
        }
    }
    width(state).map(|width| Suffix {
        signed: None,
        width: Some(width),
    })
}

fn zero_prefixed<'a>(state: &mut State<'a>) -> Option<(Base, &'a str)> {
    let mark = state.cursor;
    if state.character(&['x', 'X']) {
        return hex(state).map(|digits| (Base::Hex, digits));
    }
    if state.character(&['b', 'B']) {
        if let Some(digits) = binary(state) {
            return Some((Base::Binary, digits));
        }
        state.cursor = mark;
    }
    if decimal(state).is_some() {
        state.fail(Problem::Plain(LEADING_ZERO_NOT_ALLOWED));
        state.cursor = mark;
        return None;
    }
    Some((Base::Decimal, "0"))
}

pub fn integer_literal<'a>(state: &mut State<'a>) -> Option<IntegerLiteral<'a>> {
    let mark = state.cursor;
    let negative = sign(state).unwrap_or(false);
    let body = if state.character(&['0']) {
        zero_prefixed(state)
    } else {
        decimal(state).map(|digits| (Base::Decimal, digits))
    };
    let Some((base, digits)) = body else {
        state.cursor = mark;
        return None;
    };
    let suffix = integer_suffix(state).unwrap_or_default();
    Some(IntegerLiteral {
        negative,
        base,
        digits,
        suffix,
    })
}

#[derive(Clone, Copy)]
enum FloatKind {
    Float,
    Double,
}

struct FloatParts<'a> {
    whole: Option<&'a str>,
    fraction: Option<&'a str>,
    exponent: Option<(bool, &'a str)>,
    kind: Option<FloatKind>,
}

fn exponent<'a>(state: &mut State<'a>) -> Option<(bool, &'a str)> {
    let mark = state.cursor;
    if !state.character(&['e', 'E']) {
        return None;
    }
    let negative = sign(state).unwrap_or(false);
    let Some(digits) = decimal(state) else {
        state.cursor = mark;
        return None;
    };
    Some((negative, digits))
}

fn float_kind(state: &mut State) -> Option<FloatKind> {
    if state.character(&['f', 'F']) {
        return Some(FloatKind::Float);
    }
    if state.character(&['d', 'D']) {
        return Some(FloatKind::Double);
    }
    None
}

fn float_parts<'a>(state: &mut State<'a>) -> Option<FloatParts<'a>> {
    let mark = state.cursor;
    if let Some(whole) = decimal(state) {
        if state.character(&['.']) {
            let fraction = decimal(state);
            let exponent = exponent(state);
            let kind = float_kind(state);
            return Some(FloatParts {
                whole: Some(whole),
                fraction,
                exponent,
                kind,
            });
        }
        state.cursor = mark;
    }
    if state.character(&['.']) {
        let Some(fraction) = decimal(state) else {
            state.cursor = mark;
            return None;
        };
        let exponent = exponent(state);
        let kind = float_kind(state);
        return Some(FloatParts {
            whole: None,
            fraction: Some(fraction),
            exponent,
            kind,
        });
    }
    if let Some(whole) = decimal(state) {
        if let Some(exponent) = exponent(state) {
            let kind = float_kind(state);
            return Some(FloatParts {
                whole: Some(whole),
                fraction: None,
                exponent: Some(exponent),
                kind,
            });
        }
        state.cursor = mark;
    }
    let whole = decimal(state)?;
    let exponent = exponent(state);
    let Some(kind) = float_kind(state) else {
        state.cursor = mark;
        return None;
    };
    Some(FloatParts {
        whole: Some(whole),
        fraction: None,
        exponent,
        kind: Some(kind),
    })
}

pub fn float_literal(state: &mut State) -> Option<Tag> {
    let mark = state.cursor;
    let negative = sign(state).unwrap_or(false);
    let Some(parts) = float_parts(state) else {
        state.cursor = mark;
        return None;
    };
    match create_float(negative, &parts) {
        Ok(tag) => Some(tag),
        Err(problem) => {
            state.fail(problem);
            state.cursor = mark;
            None
        }
    }
}

fn create_float(negative: bool, parts: &FloatParts) -> Result<Tag, Problem> {
    let mut text = String::new();
    let mut append = |digits: &str| text.extend(digits.chars().filter(|c| *c != UNDERSCORE));
    if negative {
        append("-");
    }
    if let Some(whole) = parts.whole {
        append(whole);
    }
    if let Some(fraction) = parts.fraction {
        append(".");
        append(fraction);
    }
    if let Some((negative, digits)) = parts.exponent {
        append(if negative { "e-" } else { "e" });
        append(digits);
    }
    let failure = || Problem::With(NUMBER_PARSE_FAILURE, for_input_string(&text, 10));
    let tag = match parts.kind {
        Some(FloatKind::Float) => Tag::from_float(text.parse::<f32>().map_err(|_| failure())?),
        Some(FloatKind::Double) | None => {
            Tag::from_double(text.parse::<f64>().map_err(|_| failure())?)
        }
    };
    let finite = match tag {
        Tag::Float(value) => value.is_finite(),
        Tag::Double(value) => value.is_finite(),
        _ => true,
    };
    if !finite {
        return Err(Problem::Plain(INFINITY_NOT_ALLOWED));
    }
    Ok(tag)
}
