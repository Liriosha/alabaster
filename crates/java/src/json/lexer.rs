use super::reader::{
    DANGLING_NAME, EMPTY_ARRAY, EMPTY_OBJECT, JsonError, NONEMPTY_ARRAY, NONEMPTY_OBJECT, Reader,
    Token,
};

const MALFORMED_GUIDE: &str =
    "\nSee https://github.com/google/gson/blob/main/Troubleshooting.md#malformed-json";
const LENIENT: &str = "Use JsonReader.setStrictness(Strictness.LENIENT) to accept malformed JSON";
const NON_EXECUTE_PREFIX: [u16; 5] = [0x29, 0x5d, 0x7d, 0x27, 0x0a];
const DOUBLE_QUOTE: u16 = 0x22;
const SINGLE_QUOTE: u16 = 0x27;

pub(super) fn ascii_text(units: &[u16]) -> String {
    let bytes: Vec<u8> = units.iter().map(|&unit| unit as u8).collect();
    String::from_utf8(bytes).expect("units below 0x80 are valid UTF-8")
}

impl Reader {
    pub(super) fn check_lenient(&self) -> Result<(), JsonError> {
        if self.lenient {
            Ok(())
        } else {
            Err(self.syntax_error(LENIENT))
        }
    }

    pub(super) fn peek_keyword(&mut self) -> Result<Option<Token>, JsonError> {
        let (keyword, upper, token) = match self.buffer[self.pos] {
            0x74 | 0x54 => ("true", "TRUE", Token::True),
            0x66 | 0x46 => ("false", "FALSE", Token::False),
            0x6e | 0x4e => ("null", "NULL", Token::Null),
            _ => return Ok(None),
        };
        let length = keyword.len();
        for (index, (expected, expected_upper)) in keyword.bytes().zip(upper.bytes()).enumerate() {
            match self.buffer.get(self.pos + index) {
                Some(&unit) if unit == u16::from(expected) => {}
                Some(&unit) if self.lenient && unit == u16::from(expected_upper) => {}
                _ => return Ok(None),
            }
        }
        if let Some(&next) = self.buffer.get(self.pos + length)
            && self.is_literal(next)?
        {
            return Ok(None);
        }
        self.pos += length;
        Ok(Some(token))
    }

    pub(super) fn peek_number(&mut self) -> Result<Option<Token>, JsonError> {
        let mut last = 0u8;
        let mut length = 0;
        while let Some(&unit) = self.buffer.get(self.pos + length) {
            match unit {
                0x2b if last == 5 => last = 6,
                0x2d if last == 0 => last = 1,
                0x2d if last == 5 => last = 6,
                0x2b | 0x2d => return Ok(None),
                0x2e if last == 2 => last = 3,
                0x2e => return Ok(None),
                0x45 | 0x65 if last == 2 || last == 4 => last = 5,
                0x45 | 0x65 => return Ok(None),
                0x30..=0x39 => {
                    last = match last {
                        0 | 1 => 2,
                        2 if self.leading_zero(length) => return Ok(None),
                        3 => 4,
                        5 | 6 => 7,
                        other => other,
                    }
                }
                other => {
                    if self.is_literal(other)? {
                        return Ok(None);
                    }
                    break;
                }
            }
            length += 1;
        }
        if last != 2 && last != 4 && last != 7 {
            return Ok(None);
        }
        Ok(Some(Token::Number(length)))
    }

    fn leading_zero(&self, length: usize) -> bool {
        let digits = &self.buffer[self.pos..self.pos + length];
        let digits = digits.strip_prefix(&[0x2d]).unwrap_or(digits);
        digits == [0x30]
    }

    pub(super) fn is_literal(&self, unit: u16) -> Result<bool, JsonError> {
        match unit {
            0x23 | 0x2f | 0x3b | 0x3d | 0x5c => {
                self.check_lenient()?;
                Ok(false)
            }
            0x09 | 0x0a | 0x0c | 0x0d | 0x20 | 0x2c | 0x3a | 0x5b | 0x5d | 0x7b | 0x7d => Ok(false),
            _ => Ok(true),
        }
    }

    pub(super) fn unquoted(&mut self) -> Result<String, JsonError> {
        let start = self.pos;
        while let Some(&unit) = self.buffer.get(self.pos) {
            if !self.is_literal(unit)? {
                break;
            }
            self.pos += 1;
        }
        Ok(String::from_utf16_lossy(&self.buffer[start..self.pos]))
    }

    pub(super) fn quoted(&mut self, single: bool) -> Result<String, JsonError> {
        let quote = if single { SINGLE_QUOTE } else { DOUBLE_QUOTE };
        let start = self.pos;
        let mut plain = start;
        while let Some(&unit) = self.buffer.get(plain) {
            if unit == quote {
                self.pos = plain + 1;
                return Ok(ascii_text(&self.buffer[start..plain]));
            }
            if !(0x20..0x80).contains(&unit) || unit == 0x5c {
                break;
            }
            plain += 1;
        }
        let mut units: Vec<u16> = self.buffer[start..plain].to_vec();
        let mut p = plain;
        loop {
            let Some(&unit) = self.buffer.get(p) else {
                self.pos = p;
                return Err(self.syntax_error("Unterminated string"));
            };
            p += 1;
            if !self.lenient && unit < 0x20 {
                return Err(self.syntax_error(
                    "Unescaped control characters (\\u0000-\\u001F) are not allowed in strict mode",
                ));
            }
            if unit == quote {
                self.pos = p;
                return Ok(String::from_utf16_lossy(&units));
            }
            if unit == 0x5c {
                self.pos = p;
                units.push(self.escape()?);
                p = self.pos;
            } else {
                if unit == 0x0a {
                    self.line_number += 1;
                    self.line_start = p;
                }
                units.push(unit);
            }
        }
    }

    fn escape(&mut self) -> Result<u16, JsonError> {
        let Some(&escaped) = self.buffer.get(self.pos) else {
            return Err(self.syntax_error("Unterminated escape sequence"));
        };
        self.pos += 1;
        match escaped {
            0x0a if !self.lenient => {
                Err(self.syntax_error("Cannot escape a newline character in strict mode"))
            }
            0x0a => {
                self.line_number += 1;
                self.line_start = self.pos;
                Ok(escaped)
            }
            0x27 if !self.lenient => {
                Err(self.syntax_error("Invalid escaped character \"'\" in strict mode"))
            }
            0x27 | 0x22 | 0x2f | 0x5c => Ok(escaped),
            0x62 => Ok(0x08),
            0x66 => Ok(0x0c),
            0x6e => Ok(0x0a),
            0x72 => Ok(0x0d),
            0x74 => Ok(0x09),
            0x75 => self.unicode_escape(),
            _ => Err(self.syntax_error("Invalid escape sequence")),
        }
    }

    fn unicode_escape(&mut self) -> Result<u16, JsonError> {
        if self.pos + 4 > self.buffer.len() {
            return Err(self.syntax_error("Unterminated escape sequence"));
        }
        let mut result = 0u16;
        for &unit in &self.buffer[self.pos..self.pos + 4] {
            let digit = match unit {
                0x30..=0x39 => unit - 0x30,
                0x61..=0x66 => unit - 0x61 + 10,
                0x41..=0x46 => unit - 0x41 + 10,
                _ => {
                    let digits = String::from_utf16_lossy(&self.buffer[self.pos..self.pos + 4]);
                    return Err(self.syntax_error(&format!("Malformed Unicode escape \\u{digits}")));
                }
            };
            result = (result << 4) + digit;
        }
        self.pos += 4;
        Ok(result)
    }

    pub(super) fn consume_non_execute_prefix(&mut self) -> Result<(), JsonError> {
        self.next_non_whitespace(true)?;
        self.pos -= 1;
        if self
            .buffer
            .get(self.pos..self.pos + NON_EXECUTE_PREFIX.len())
            == Some(&NON_EXECUTE_PREFIX)
        {
            self.pos += NON_EXECUTE_PREFIX.len();
        }
        Ok(())
    }

    pub(super) fn next_non_whitespace(
        &mut self,
        throw_on_end: bool,
    ) -> Result<Option<u8>, JsonError> {
        loop {
            let Some(&unit) = self.buffer.get(self.pos) else {
                if throw_on_end {
                    return Err(JsonError::EndOfInput(format!(
                        "End of input{}",
                        self.location()
                    )));
                }
                return Ok(None);
            };
            self.pos += 1;
            match unit {
                0x0a => {
                    self.line_number += 1;
                    self.line_start = self.pos;
                }
                0x20 | 0x0d | 0x09 => {}
                0x2f if self.pos == self.buffer.len() => return Ok(Some(b'/')),
                0x2f => {
                    self.check_lenient()?;
                    match self.buffer[self.pos] {
                        0x2a => {
                            self.pos += 1;
                            self.skip_comment()?;
                        }
                        0x2f => {
                            self.pos += 1;
                            self.skip_to_end_of_line();
                        }
                        _ => return Ok(Some(b'/')),
                    }
                }
                0x23 => {
                    self.check_lenient()?;
                    self.skip_to_end_of_line();
                }
                other => return Ok(Some(u8::try_from(other).unwrap_or(0))),
            }
        }
    }

    fn skip_comment(&mut self) -> Result<(), JsonError> {
        while self.pos + 2 <= self.buffer.len() {
            if self.buffer[self.pos] == 0x0a {
                self.line_number += 1;
                self.line_start = self.pos + 1;
            } else if self.buffer[self.pos..self.pos + 2] == [0x2a, 0x2f] {
                self.pos += 2;
                return Ok(());
            }
            self.pos += 1;
        }
        Err(self.syntax_error("Unterminated comment"))
    }

    fn skip_to_end_of_line(&mut self) {
        while let Some(&unit) = self.buffer.get(self.pos) {
            self.pos += 1;
            if unit == 0x0a {
                self.line_number += 1;
                self.line_start = self.pos;
                return;
            }
            if unit == 0x0d {
                return;
            }
        }
    }

    pub(super) fn syntax_error(&self, message: &str) -> JsonError {
        JsonError::Malformed(format!("{message}{}{MALFORMED_GUIDE}", self.location()))
    }

    pub(super) fn location(&self) -> String {
        format!(
            " at line {} column {} path {}",
            self.line_number + 1,
            self.pos - self.line_start + 1,
            self.path()
        )
    }

    fn path(&self) -> String {
        let mut path = String::from("$");
        for (index, scope) in self.stack.iter().enumerate() {
            match *scope {
                EMPTY_ARRAY | NONEMPTY_ARRAY => {
                    path.push_str(&format!("[{}]", self.indices[index]))
                }
                EMPTY_OBJECT | DANGLING_NAME | NONEMPTY_OBJECT => {
                    path.push('.');
                    if let Some(name) = &self.names[index] {
                        path.push_str(name);
                    }
                }
                _ => {}
            }
        }
        path
    }
}
