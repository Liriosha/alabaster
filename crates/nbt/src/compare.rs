use crate::{Compound, Tag};

pub fn compounds_match(expected: &Compound, actual: &Compound) -> bool {
    actual.len() >= expected.len()
        && expected.iter().all(|(key, value)| {
            actual
                .get(key)
                .is_some_and(|found| tags_match(value, found))
        })
}

pub fn tags_match(expected: &Tag, actual: &Tag) -> bool {
    match (expected, actual) {
        (Tag::Compound(expected), Tag::Compound(actual)) => compounds_match(expected, actual),
        (Tag::List(expected), Tag::List(actual)) => {
            if expected.is_empty() {
                return actual.is_empty();
            }
            actual.len() >= expected.len()
                && expected
                    .iter()
                    .all(|wanted| actual.iter().any(|value| tags_match(wanted, value)))
        }
        _ => expected == actual,
    }
}
