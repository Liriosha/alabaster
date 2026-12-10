use calcite_java::string_hash;

pub fn world_seed(text: &str) -> i64 {
    parse_seed(text).unwrap_or_else(random_seed)
}

fn parse_seed(text: &str) -> Option<i64> {
    let trimmed = text.trim_matches(|character: char| character <= ' ');
    if trimmed.is_empty() {
        return None;
    }
    Some(
        trimmed
            .parse()
            .unwrap_or_else(|_| i64::from(string_hash(trimmed))),
    )
}

pub fn random_seed() -> i64 {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("the operating system provides random numbers");
    i64::from_le_bytes(bytes)
}
