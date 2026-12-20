use std::fs;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Str(String),
    Int(i64),
    Ident(String),
    Punct(char),
}

impl Token {
    pub fn is(&self, punct: char) -> bool {
        *self == Token::Punct(punct)
    }

    pub fn ident(&self) -> Option<&str> {
        match self {
            Token::Ident(name) => Some(name),
            _ => None,
        }
    }

    pub fn string(&self) -> Option<&str> {
        match self {
            Token::Str(text) => Some(text),
            _ => None,
        }
    }

    pub fn int(&self) -> Option<i64> {
        match self {
            Token::Int(value) => Some(*value),
            _ => None,
        }
    }
}

pub fn read_tokens(path: &Path) -> Vec<Token> {
    println!("cargo:rerun-if-changed={}", path.display());
    let text = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    tokenize(&text)
}

fn tokenize(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
        } else if c == '"' {
            let (value, end) = string_literal(&chars, i + 1, '"');
            tokens.push(Token::Str(value));
            i = end;
        } else if c == '\'' {
            let (_, end) = string_literal(&chars, i + 1, '\'');
            tokens.push(Token::Punct('\''));
            i = end;
        } else if c.is_ascii_digit()
            || (c == '-'
                && chars.get(i + 1).is_some_and(char::is_ascii_digit)
                && number_may_start(&tokens))
        {
            let start = i;
            i += 1;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_')
            {
                i += 1;
            }
            let literal: String = chars[start..i].iter().filter(|c| **c != '_').collect();
            let digits = literal.trim_end_matches(['L', 'l']);
            match digits.parse::<i64>() {
                Ok(value) => tokens.push(Token::Int(value)),
                Err(_) => tokens.push(Token::Ident(literal)),
            }
        } else if c.is_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric()
                    || chars[i] == '_'
                    || chars[i] == '$'
                    || (chars[i] == '.'
                        && chars
                            .get(i + 1)
                            .is_some_and(|next| next.is_alphabetic() || *next == '_')))
            {
                i += 1;
            }
            tokens.push(Token::Ident(chars[start..i].iter().collect()));
        } else {
            tokens.push(Token::Punct(c));
            i += 1;
        }
    }
    tokens
}

fn number_may_start(tokens: &[Token]) -> bool {
    matches!(
        tokens.last(),
        Some(Token::Punct('(' | ',' | '=' | '{' | '['))
    )
}

fn string_literal(chars: &[char], mut i: usize, quote: char) -> (String, usize) {
    let mut value = String::new();
    loop {
        match chars[i] {
            c if c == quote => return (value, i + 1),
            '\\' => {
                let (decoded, next) = escape(chars, i + 1);
                value.push(decoded);
                i = next;
            }
            c => {
                value.push(c);
                i += 1;
            }
        }
    }
}

fn escape(chars: &[char], i: usize) -> (char, usize) {
    match chars[i] {
        'n' => ('\n', i + 1),
        't' => ('\t', i + 1),
        'r' => ('\r', i + 1),
        'u' => {
            let mut start = i;
            while chars[start] == 'u' {
                start += 1;
            }
            let hex: String = chars[start..start + 4].iter().collect();
            let code = u32::from_str_radix(&hex, 16).expect("unicode escape");
            (char::from_u32(code).expect("unicode escape"), start + 4)
        }
        other => (other, i + 1),
    }
}

pub fn declaration<'a>(tokens: &'a [Token], name: &str) -> &'a [Token] {
    let start = (0..tokens.len().saturating_sub(1))
        .find(|&i| tokens[i].ident() == Some(name) && tokens[i + 1].is('='))
        .unwrap_or_else(|| panic!("declaration {name} not found"))
        + 2;
    let mut depth = 0i32;
    for (offset, token) in tokens[start..].iter().enumerate() {
        match token {
            Token::Punct('(' | '{' | '[') => depth += 1,
            Token::Punct(')' | '}' | ']') => depth -= 1,
            Token::Punct(';') if depth == 0 => return &tokens[start..start + offset],
            _ => {}
        }
    }
    panic!("declaration {name} has no end")
}

pub fn matching(tokens: &[Token], open: usize) -> usize {
    let (left, right) = match tokens[open] {
        Token::Punct('(') => ('(', ')'),
        Token::Punct('{') => ('{', '}'),
        _ => panic!("no bracket at {open}"),
    };
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate().skip(open) {
        if token.is(left) {
            depth += 1;
        } else if token.is(right) {
            depth -= 1;
            if depth == 0 {
                return i;
            }
        }
    }
    panic!("unbalanced brackets")
}
