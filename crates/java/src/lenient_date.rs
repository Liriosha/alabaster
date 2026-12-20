use crate::java_calendar::{Fields, wall_millis};
use crate::zone_names::{self, NameMatch};

const MILLIS_PER_MINUTE: i64 = 60_000;
const GMT: &str = "GMT";
const SPACE_SEPARATORS: [char; 17] = [
    ' ', '\u{a0}', '\u{1680}', '\u{2000}', '\u{2001}', '\u{2002}', '\u{2003}', '\u{2004}',
    '\u{2005}', '\u{2006}', '\u{2007}', '\u{2008}', '\u{2009}', '\u{200a}', '\u{202f}', '\u{205f}',
    '\u{3000}',
];

pub(crate) enum ZoneText {
    Offset(i64),
    Named(NameMatch),
}

pub(crate) struct Parsed {
    pub wall: i64,
    pub zone: ZoneText,
}

struct Cursor {
    text: Vec<char>,
    at: usize,
    preferred: [Option<usize>; 2],
}

pub(crate) fn parse_stored(text: &str, preferred: [Option<usize>; 2]) -> Option<Parsed> {
    let mut cursor = Cursor {
        text: text.chars().collect(),
        at: 0,
        preferred,
    };
    let year = cursor.number()?;
    cursor.literal('-')?;
    let month = cursor.number()?.wrapping_sub(1);
    cursor.literal('-')?;
    let day = cursor.number()?;
    cursor.literal(' ')?;
    let hour = cursor.number()?;
    cursor.literal(':')?;
    let minute = cursor.number()?;
    cursor.literal(':')?;
    let second = cursor.number()?;
    cursor.literal(' ')?;
    let zone = cursor.zone()?;
    Some(Parsed {
        wall: wall_millis(&Fields {
            year,
            month,
            day,
            hour,
            minute,
            second,
        }),
        zone,
    })
}

impl Cursor {
    fn peek(&self) -> Option<char> {
        self.text.get(self.at).copied()
    }

    fn literal(&mut self, expected: char) -> Option<()> {
        let actual = self.peek()?;
        let spaces = SPACE_SEPARATORS.contains(&actual) && SPACE_SEPARATORS.contains(&expected);
        (actual == expected || spaces).then(|| self.at += 1)
    }

    fn skip_blanks(&mut self) -> Option<()> {
        while self.peek()? == ' ' || self.peek()? == '\t' {
            self.at += 1;
        }
        Some(())
    }

    fn number(&mut self) -> Option<i32> {
        self.skip_blanks()?;
        let (value, end) = crate::decimal_format::parse_int(&self.text, self.at)?;
        self.at = end;
        Some(value)
    }

    fn zone(&mut self) -> Option<ZoneText> {
        let start = self.at;
        self.skip_blanks()?;
        let sign = match self.peek()? {
            '+' => 1,
            '-' => -1,
            _ if self.starts_gmt(start) => return self.gmt_zone(start).map(ZoneText::Offset),
            _ => return self.named_zone(),
        };
        self.at += 1;
        self.numeric_zone(sign, false).map(ZoneText::Offset)
    }

    fn starts_gmt(&self, start: usize) -> bool {
        let named: String = self.text.iter().skip(start).take(GMT.len()).collect();
        matches!(self.peek(), Some('G' | 'g')) && named.eq_ignore_ascii_case(GMT)
    }

    fn gmt_zone(&mut self, start: usize) -> Option<i64> {
        self.at = start + GMT.len();
        let sign = match self.peek() {
            Some('+') => 1,
            Some('-') => -1,
            _ => return Some(0),
        };
        self.at += 1;
        self.numeric_zone(sign, true)
    }

    fn named_zone(&mut self) -> Option<ZoneText> {
        let found = zone_names::find_name(&self.text[self.at..], self.preferred)?;
        self.at += found.length;
        Some(ZoneText::Named(found))
    }

    fn numeric_zone(&mut self, sign: i64, colon: bool) -> Option<i64> {
        let mut hours = i64::from(self.zone_digit()?);
        let next = self.peek()?;
        match next.to_digit(10).filter(|_| next.is_ascii_digit()) {
            Some(digit) => {
                self.at += 1;
                hours = hours * 10 + i64::from(digit);
            }
            None if colon => {}
            None => return None,
        }
        if hours > 23 {
            return None;
        }
        if colon {
            (self.peek()? == ':').then(|| self.at += 1)?;
        }
        let minutes = i64::from(self.zone_digit()?) * 10 + i64::from(self.zone_digit()?);
        if minutes > 59 {
            return None;
        }
        Some((minutes + hours * 60) * MILLIS_PER_MINUTE * sign)
    }

    fn zone_digit(&mut self) -> Option<u32> {
        let character = self.peek().filter(char::is_ascii_digit)?;
        self.at += 1;
        character.to_digit(10)
    }
}
