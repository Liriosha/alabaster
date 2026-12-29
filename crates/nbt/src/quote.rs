const DOUBLE_QUOTE: char = '"';
const SINGLE_QUOTE: char = '\'';
const ESCAPE: char = '\\';

pub fn quote_and_escape(text: &str) -> String {
    let mut body = String::with_capacity(text.len());
    let mut quote = None;
    for c in text.chars() {
        match c {
            ESCAPE => body.push_str("\\\\"),
            DOUBLE_QUOTE | SINGLE_QUOTE => {
                let other = if c == DOUBLE_QUOTE {
                    SINGLE_QUOTE
                } else {
                    DOUBLE_QUOTE
                };
                if *quote.get_or_insert(other) == c {
                    body.push(ESCAPE);
                }
                body.push(c);
            }
            _ => match escape_control(c) {
                Some(escaped) => {
                    body.push(ESCAPE);
                    body.push_str(&escaped);
                }
                None => body.push(c),
            },
        }
    }
    let quote = quote.unwrap_or(DOUBLE_QUOTE);
    format!("{quote}{body}{quote}")
}

fn escape_control(c: char) -> Option<String> {
    match c {
        '\u{8}' => Some("b".to_owned()),
        '\t' => Some("t".to_owned()),
        '\n' => Some("n".to_owned()),
        '\u{c}' => Some("f".to_owned()),
        '\r' => Some("r".to_owned()),
        c if c < ' ' => Some(format!("x{:02X}", u32::from(c))),
        _ => None,
    }
}
