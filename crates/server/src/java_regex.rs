use fancy_regex::Regex;

const ESCAPE: char = '\\';
const DIGITS: &str = "0-9";
const WORD: &str = "a-zA-Z_0-9";
const SPACES: &str = " \\t\\n\\x0B\\f\\r";
const HORIZONTAL: &str =
    " \\t\\xA0\\x{1680}\\x{180e}\\x{2000}-\\x{200a}\\x{202f}\\x{205f}\\x{3000}";
const VERTICAL: &str = "\\n\\x0B\\f\\r\\x{85}\\x{2028}\\x{2029}";
const LINE_BREAK: &str = "(?:\\r\\n|[\\n\\x0B\\f\\r\\x{85}\\x{2028}\\x{2029}])";
const BEFORE_LAST_BREAK: &str = "(?=\\n?\\z)";
const QUOTE_END: [char; 2] = [ESCAPE, 'E'];
const POSIX: [(&str, &str); 13] = [
    ("Lower", "lower"),
    ("Upper", "upper"),
    ("ASCII", "ascii"),
    ("Alpha", "alpha"),
    ("Digit", "digit"),
    ("Alnum", "alnum"),
    ("Punct", "punct"),
    ("Graph", "graph"),
    ("Print", "print"),
    ("Blank", "blank"),
    ("Cntrl", "cntrl"),
    ("XDigit", "xdigit"),
    ("Space", "space"),
];
const SCRIPT_PREFIX: &str = "Is";
const OCTAL: u32 = 8;
const OCTAL_LIMIT: u32 = 0o377;
const HEX: u32 = 16;
const UNICODE_DIGITS: usize = 4;
const CONTROL_BIT: u32 = 64;

pub struct JavaPattern(Regex);

impl JavaPattern {
    pub fn finding(pattern: &str) -> Result<JavaPattern, String> {
        compiled(&translated(pattern))
    }

    pub fn matching(pattern: &str) -> Result<JavaPattern, String> {
        compiled(&format!("^(?:{})\\z", translated(pattern)))
    }

    pub fn accepts(&self, text: &str) -> bool {
        self.0.is_match(text).unwrap_or(false)
    }
}

fn compiled(expression: &str) -> Result<JavaPattern, String> {
    Regex::new(expression)
        .map(JavaPattern)
        .map_err(|error| error.to_string())
}

struct Translation<'p> {
    chars: &'p [char],
    at: usize,
    classes: usize,
    out: String,
}

fn translated(pattern: &str) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let mut translation = Translation {
        chars: &chars,
        at: 0,
        classes: 0,
        out: String::new(),
    };
    while let Some(c) = translation.take() {
        match c {
            ESCAPE => translation.escape(),
            '[' => {
                translation.classes += 1;
                translation.out.push(c);
            }
            ']' if translation.classes > 0 => {
                translation.classes -= 1;
                translation.out.push(c);
            }
            other => translation.out.push(other),
        }
    }
    translation.out
}

impl Translation<'_> {
    fn take(&mut self) -> Option<char> {
        let found = self.chars.get(self.at).copied();
        self.at += usize::from(found.is_some());
        found
    }

    fn set(&mut self, members: &str, negated: bool) {
        match (negated, self.classes > 0) {
            (true, _) => self.out.push_str(&format!("[^{members}]")),
            (false, true) => self.out.push_str(members),
            (false, false) => self.out.push_str(&format!("[{members}]")),
        }
    }

    fn code(&mut self, code: u32) {
        self.out.push_str(&format!("\\x{{{code:x}}}"));
    }

    fn escape(&mut self) {
        let Some(escaped) = self.take() else {
            self.out.push(ESCAPE);
            return;
        };
        match escaped {
            'Q' => self.quote(),
            'E' => {}
            'd' | 'D' => self.set(DIGITS, escaped == 'D'),
            'w' | 'W' => self.set(WORD, escaped == 'W'),
            's' | 'S' => self.set(SPACES, escaped == 'S'),
            'h' | 'H' => self.set(HORIZONTAL, escaped == 'H'),
            'v' | 'V' => self.set(VERTICAL, escaped == 'V'),
            'R' => self.out.push_str(LINE_BREAK),
            'Z' => self.out.push_str(BEFORE_LAST_BREAK),
            'e' => self.code(0x1B),
            'a' => self.code(0x07),
            'c' => match self.take() {
                Some(control) => self.code(control as u32 ^ CONTROL_BIT),
                None => self.out.push_str("\\c"),
            },
            '0' => self.octal(),
            'u' => self.unicode(),
            'p' | 'P' => self.property(escaped == 'P'),
            other => {
                self.out.push(ESCAPE);
                self.out.push(other);
            }
        }
    }

    fn quote(&mut self) {
        while self.at < self.chars.len() {
            if self.chars[self.at..].starts_with(&QUOTE_END) {
                self.at += QUOTE_END.len();
                return;
            }
            let c = self.chars[self.at];
            self.at += 1;
            if c.is_ascii_punctuation() || c.is_ascii_whitespace() {
                self.code(c as u32);
            } else {
                self.out.push(c);
            }
        }
    }

    fn octal(&mut self) {
        let mut value = 0;
        let mut digits = 0;
        while let Some(digit) = self.chars.get(self.at).and_then(|c| c.to_digit(OCTAL)) {
            if digits == 3 || value * OCTAL + digit > OCTAL_LIMIT {
                break;
            }
            value = value * OCTAL + digit;
            digits += 1;
            self.at += 1;
        }
        match digits {
            0 => self.out.push_str("\\0"),
            _ => self.code(value),
        }
    }

    fn unicode(&mut self) {
        let digits: Option<Vec<u32>> = self
            .chars
            .get(self.at..self.at + UNICODE_DIGITS)
            .and_then(|digits| digits.iter().map(|c| c.to_digit(HEX)).collect());
        match digits {
            Some(digits) => {
                self.at += UNICODE_DIGITS;
                self.code(
                    digits
                        .into_iter()
                        .fold(0, |value, digit| value * HEX + digit),
                );
            }
            None => self.out.push_str("\\u"),
        }
    }

    fn property(&mut self, negated: bool) {
        let letter = if negated { 'P' } else { 'p' };
        let rest = &self.chars[self.at..];
        let name: Option<String> = match rest.first() {
            Some('{') => rest
                .iter()
                .position(|c| *c == '}')
                .map(|end| rest[1..end].iter().collect()),
            _ => None,
        };
        let Some(name) = name else {
            self.out.push(ESCAPE);
            self.out.push(letter);
            return;
        };
        self.at += name.chars().count() + 2;
        if let Some((_, posix)) = POSIX.iter().find(|(java, _)| *java == name) {
            let caret = if negated { "^" } else { "" };
            match self.classes > 0 {
                true => self.out.push_str(&format!("[:{caret}{posix}:]")),
                false => self.out.push_str(&format!("[[:{caret}{posix}:]]")),
            }
            return;
        }
        let name = name.strip_prefix(SCRIPT_PREFIX).unwrap_or(&name);
        self.out.push_str(&format!("\\{letter}{{{name}}}"));
    }
}
