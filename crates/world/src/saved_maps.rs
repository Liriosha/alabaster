use calcite_codec::{DataResult, Message};
use calcite_nbt::{Compound, Tag};

pub struct Parsed<T> {
    pub value: T,
    pub problem: Option<String>,
}

impl<T> Parsed<T> {
    pub fn of(result: DataResult<'_, T>, fresh: impl FnOnce() -> T) -> Parsed<T> {
        match result {
            DataResult::Success(value) => Parsed {
                value,
                problem: None,
            },
            DataResult::Error(message, partial) => {
                let problem = Some(message.render());
                Parsed {
                    value: partial.unwrap_or_else(fresh),
                    problem,
                }
            }
        }
    }
}

pub fn map_result<'a, T>((values, problem): (Vec<T>, Option<String>)) -> DataResult<'a, Vec<T>> {
    match problem {
        None => DataResult::Success(values),
        Some(problem) => DataResult::Error(Message::new(move || problem), Some(values)),
    }
}

pub fn reversed_join(messages: Vec<String>) -> Option<String> {
    let mut messages = messages;
    messages.reverse();
    (!messages.is_empty()).then(|| messages.join("; "))
}

pub fn decode_map<T>(
    data: &Compound,
    mut entry: impl FnMut(&str, &Tag) -> Result<T, String>,
) -> (Vec<T>, Option<String>) {
    decode_entries(data, |key, tag| match entry(key, tag) {
        Ok(value) => (Some(value), None),
        Err(message) => (None, Some(message)),
    })
}

pub fn map_entry<K, T>(
    key: Result<K, String>,
    value: DataResult<'_, T>,
) -> (Option<(K, T)>, Option<String>) {
    match (key, value) {
        (Ok(key), DataResult::Success(value)) => (Some((key, value)), None),
        (Ok(key), DataResult::Error(message, partial)) => {
            (partial.map(|value| (key, value)), Some(message.render()))
        }
        (Err(key), DataResult::Success(_)) => (None, Some(key)),
        (Err(key), DataResult::Error(message, _)) => {
            (None, reversed_join(vec![key, message.render()]))
        }
    }
}

pub fn decode_entries<T>(
    data: &Compound,
    mut entry: impl FnMut(&str, &Tag) -> (Option<T>, Option<String>),
) -> (Vec<T>, Option<String>) {
    let mut decoded = Vec::new();
    let mut messages = Vec::new();
    let mut failed = Compound::new();
    for (key, tag) in data.iter_java_order() {
        let (value, message) = entry(key, tag);
        decoded.extend(value);
        if let Some(message) = message {
            messages.push(message);
            failed.insert(key.to_owned(), tag.clone());
        }
    }
    let problem = reversed_join(messages)
        .map(|message| format!("{message} missed input: {}", Tag::Compound(failed)));
    (decoded, problem)
}

pub fn dispatched_key_error(message: String) -> String {
    format!("{message}; {message}")
}

pub fn identifier_key(key: &str) -> Result<String, String> {
    calcite_data::identifier::read(key)
        .map_err(|message| format!("Not a valid resource location: {key} {message}"))
}
