use std::sync::LazyLock;

const ZONE_NAMES: &str = include_str!("../data/zone_names.txt");
const NAME_COUNT: usize = 4;

pub(crate) struct ZoneRow {
    pub id: String,
    pub rules_id: String,
    pub raw_millis: i64,
    pub dst_millis: i64,
    names: [Vec<char>; NAME_COUNT],
}

pub(crate) struct NameMatch {
    pub row: usize,
    pub index: usize,
    pub length: usize,
}

static ROWS: LazyLock<Result<Vec<ZoneRow>, String>> = LazyLock::new(|| {
    ZONE_NAMES
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(zone_row)
        .collect()
});

fn zone_row(line: &str) -> Result<ZoneRow, String> {
    let bad = || format!("bad zone name line {line:?}");
    let fields: Vec<&str> = line.split('|').collect();
    let [id, rules_id, raw, dst, names @ ..] = fields.as_slice() else {
        return Err(bad());
    };
    let names: [&str; NAME_COUNT] = names.try_into().map_err(|_| bad())?;
    if id.is_empty() || rules_id.is_empty() || names.iter().any(|name| name.is_empty()) {
        return Err(bad());
    }
    Ok(ZoneRow {
        id: (*id).to_owned(),
        rules_id: (*rules_id).to_owned(),
        raw_millis: raw.parse().map_err(|_| bad())?,
        dst_millis: dst.parse().map_err(|_| bad())?,
        names: names.map(|name| name.chars().collect()),
    })
}

pub fn check() -> Result<(), String> {
    rows().map(|_| ())
}

fn rows() -> Result<&'static [ZoneRow], String> {
    ROWS.as_deref().map_err(Clone::clone)
}

pub(crate) fn row(index: usize) -> Option<&'static ZoneRow> {
    rows().ok()?.get(index)
}

pub(crate) fn row_of_id(id: &str) -> Option<usize> {
    rows().ok()?.iter().position(|row| row.id == id)
}

impl ZoneRow {
    pub fn name(&self, index: usize) -> String {
        self.names[index - 1].iter().collect()
    }

    fn matching_name(&self, text: &[char]) -> Option<(usize, usize)> {
        self.names
            .iter()
            .position(|name| starts_without_case(text, name))
            .map(|position| (position + 1, self.names[position].len()))
    }

    pub fn same_name_both_ways(&self, index: usize) -> bool {
        index <= 2 && equal_without_case(&self.names[index - 1], &self.names[index + 1])
    }
}

pub(crate) fn find_name(text: &[char], preferred: [Option<usize>; 2]) -> Option<NameMatch> {
    let rows = rows().ok()?;
    let in_row = |row: usize| {
        rows.get(row)?
            .matching_name(text)
            .map(|(index, length)| NameMatch { row, index, length })
    };
    preferred
        .into_iter()
        .flatten()
        .find_map(in_row)
        .or_else(|| (0..rows.len()).find_map(in_row))
}

fn starts_without_case(text: &[char], name: &[char]) -> bool {
    text.len() >= name.len() && equal_without_case(&text[..name.len()], name)
}

fn equal_without_case(left: &[char], right: &[char]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(&left, &right)| same_letter(left, right))
}

fn same_letter(left: char, right: char) -> bool {
    if left == right {
        return true;
    }
    let (left, right) = (upper(left), upper(right));
    left == right || lower(left) == lower(right)
}

fn upper(letter: char) -> char {
    single(letter.to_uppercase()).unwrap_or(letter)
}

fn lower(letter: char) -> char {
    single(letter.to_lowercase()).unwrap_or(letter)
}

fn single(mut mapped: impl Iterator<Item = char>) -> Option<char> {
    let first = mapped.next()?;
    mapped.next().is_none().then_some(first)
}
