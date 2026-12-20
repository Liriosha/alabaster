use jiff::fmt::strtime;

const ILLEGAL: [char; 16] = [
    '/', '\n', '\r', '\t', '\0', '\u{c}', '`', '?', '*', '\\', '<', '>', '|', '"', ':', '.',
];
const FILENAME_DATE: &str = "%Y-%m-%d_%H.%M.%S";

pub fn sanitize_name(name: &str) -> String {
    name.chars()
        .map(|c| if ILLEGAL.contains(&c) { '_' } else { c })
        .collect()
}

pub fn filename_date_time() -> String {
    strtime::format(FILENAME_DATE, &calcite_java::time_zone::now()).unwrap_or_default()
}
