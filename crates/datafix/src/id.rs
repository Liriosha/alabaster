pub fn valid_path(path: &str) -> bool {
    path.bytes()
        .all(|c| matches!(c, b'_' | b'-' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'.'))
}

pub fn valid_namespace(namespace: &str) -> bool {
    namespace != ".."
        && namespace
            .bytes()
            .all(|c| matches!(c, b'_' | b'-' | b'a'..=b'z' | b'0'..=b'9' | b'.'))
}

pub fn by_separator(id: &str, separator: char) -> Option<(String, String)> {
    let (namespace, path) = match id.find(separator) {
        Some(0) => ("minecraft", &id[1..]),
        Some(at) => (&id[..at], &id[at + 1..]),
        None => ("minecraft", id),
    };
    (valid_namespace(namespace) && valid_path(path))
        .then(|| (namespace.to_owned(), path.to_owned()))
}

pub fn try_parse(id: &str) -> Option<(String, String)> {
    by_separator(id, ':')
}

pub fn namespaced(id: &str) -> String {
    match try_parse(id) {
        Some((namespace, path)) => format!("{namespace}:{path}"),
        None => id.to_owned(),
    }
}
