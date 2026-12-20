use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn digits(&mut self, count: usize) -> Option<i64> {
        let slice = self.bytes.get(self.at..self.at + count)?;
        if !slice.iter().all(u8::is_ascii_digit) {
            return None;
        }
        self.at += count;
        Some(
            slice
                .iter()
                .fold(0, |value, digit| value * 10 + i64::from(digit - b'0')),
        )
    }

    fn literal(&mut self, expected: u8) -> Option<()> {
        (self.bytes.get(self.at) == Some(&expected)).then(|| self.at += 1)
    }
}

pub fn parse_iso_instant(text: &str) -> Result<Timestamp, String> {
    let mut cursor = Cursor {
        bytes: text.as_bytes(),
        at: 0,
    };
    let fields = read_fields(&mut cursor)
        .ok_or_else(|| format!("Text '{text}' could not be parsed at index {}", cursor.at))?;
    if cursor.at != text.len() {
        return Err(format!(
            "Text '{text}' could not be parsed, unparsed text found at index {}",
            cursor.at
        ));
    }
    let [year, month, day, hour, minute, second, nanos, offset] = fields;
    for (name, value, low, high) in [
        ("MonthOfYear", month, 1, 12),
        ("DayOfMonth", day, 1, 31),
        ("HourOfDay", hour, 0, 23),
        ("MinuteOfHour", minute, 0, 59),
        ("SecondOfMinute", second, 0, 60),
    ] {
        if !(low..=high).contains(&value) {
            return Err(format!(
                "Text '{text}' could not be parsed: Invalid value for {name} (valid values {low} - {high}): {value}"
            ));
        }
    }
    let civil = Date::new(year as i16, month as i8, day as i8)
        .map_err(|_| format!("Text '{text}' could not be parsed: Invalid date"))?
        .at(hour as i8, minute as i8, second.min(59) as i8, nanos as i32);
    let zoned = civil
        .to_zoned_datetime(TimeZone::UTC)
        .map_err(|error| format!("Text '{text}' could not be parsed: {error}"))?;
    Ok(zoned.timestamp() - jiff::SignedDuration::from_secs(offset))
}

fn read_fields(cursor: &mut Cursor) -> Option<[i64; 8]> {
    let year = cursor.digits(4)?;
    cursor.literal(b'-')?;
    let month = cursor.digits(2)?;
    cursor.literal(b'-')?;
    let day = cursor.digits(2)?;
    cursor.literal(b'T')?;
    let hour = cursor.digits(2)?;
    cursor.literal(b':')?;
    let minute = cursor.digits(2)?;
    cursor.literal(b':')?;
    let second = cursor.digits(2)?;
    let nanos = fraction(cursor);
    let offset = offset(cursor)?;
    Some([year, month, day, hour, minute, second, nanos, offset])
}

fn fraction(cursor: &mut Cursor) -> i64 {
    if cursor.bytes.get(cursor.at) != Some(&b'.') {
        return 0;
    }
    let start = cursor.at + 1;
    let length = cursor.bytes[start..]
        .iter()
        .take(9)
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if length == 0 {
        return 0;
    }
    cursor.at = start + length;
    let digits = &cursor.bytes[start..start + length];
    let value = digits
        .iter()
        .fold(0i64, |value, digit| value * 10 + i64::from(digit - b'0'));
    value * 10i64.pow(9 - length as u32)
}

fn offset(cursor: &mut Cursor) -> Option<i64> {
    match cursor.bytes.get(cursor.at) {
        Some(b'Z') => {
            cursor.at += 1;
            Some(0)
        }
        Some(&sign @ (b'+' | b'-')) => {
            cursor.at += 1;
            let hours = cursor.digits(2)?;
            cursor.literal(b':')?;
            let minutes = cursor.digits(2)?;
            let seconds = (hours * 3600 + minutes * 60) * if sign == b'-' { -1 } else { 1 };
            Some(seconds)
        }
        _ => None,
    }
}
