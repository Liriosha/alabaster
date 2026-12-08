use std::panic;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use super::element::JsonElement;
use super::lexer::ascii_text;

pub(super) const EMPTY_ARRAY: u8 = 1;
pub(super) const NONEMPTY_ARRAY: u8 = 2;
pub(super) const EMPTY_OBJECT: u8 = 3;
pub(super) const DANGLING_NAME: u8 = 4;
pub(super) const NONEMPTY_OBJECT: u8 = 5;
const EMPTY_DOCUMENT: u8 = 6;
const NONEMPTY_DOCUMENT: u8 = 7;
const NESTING_LIMIT: usize = 255;
const BYTE_ORDER_MARK: u16 = 0xfeff;
const PARALLEL_BYTES: usize = 1 << 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonError {
    Malformed(String),
    EndOfInput(String),
}

impl JsonError {
    pub fn cause(&self) -> String {
        match self {
            JsonError::Malformed(message) => {
                format!("com.google.gson.stream.MalformedJsonException: {message}")
            }
            JsonError::EndOfInput(message) => format!("java.io.EOFException: {message}"),
        }
    }

    pub fn syntax_exception(&self) -> String {
        format!("com.google.gson.JsonSyntaxException: {}", self.cause())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Token {
    BeginObject,
    EndObject,
    BeginArray,
    EndArray,
    True,
    False,
    Null,
    Quoted(bool),
    Unquoted,
    Name(Quoting),
    Number(usize),
    End,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Quoting {
    Double,
    Single,
    Bare,
}

pub fn parse_strict(text: &str) -> Result<JsonElement, JsonError> {
    parse(text, false)
}

pub fn parse_strict_all(texts: &[&str]) -> Vec<Result<JsonElement, JsonError>> {
    let bytes: usize = texts.iter().map(|text| text.len()).sum();
    let workers = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(texts.len());
    if workers < 2 || bytes < PARALLEL_BYTES {
        return texts.iter().map(|text| parse_strict(text)).collect();
    }
    let next = AtomicUsize::new(0);
    let work = || {
        let mut parsed = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(text) = texts.get(index) else {
                return parsed;
            };
            parsed.push((index, parse_strict(text)));
        }
    };
    let batches: Vec<Vec<(usize, Result<JsonElement, JsonError>)>> = thread::scope(|scope| {
        let handles: Vec<_> = (1..workers).map(|_| scope.spawn(work)).collect();
        let mut batches = vec![work()];
        batches.extend(handles.into_iter().map(|handle| {
            handle
                .join()
                .unwrap_or_else(|payload| panic::resume_unwind(payload))
        }));
        batches
    });
    let mut results: Vec<Option<Result<JsonElement, JsonError>>> =
        texts.iter().map(|_| None).collect();
    for (index, result) in batches.into_iter().flatten() {
        results[index] = Some(result);
    }
    results
        .into_iter()
        .map(|result| result.expect("every text is parsed by one worker"))
        .collect()
}

pub fn parse_lenient(text: &str) -> Result<JsonElement, JsonError> {
    parse(text, true)
}

pub fn parse_value_strict(text: &str) -> Result<JsonElement, JsonError> {
    let mut reader = Reader::new(text, false);
    let first = reader.peek()?;
    reader.read_element(first)
}

fn parse(text: &str, lenient: bool) -> Result<JsonElement, JsonError> {
    let mut reader = Reader::new(text, lenient);
    let first = match reader.peek() {
        Err(JsonError::EndOfInput(_)) => return Ok(JsonElement::Null),
        other => other?,
    };
    let element = reader.read_element(first)?;
    reader.lenient = false;
    if element != JsonElement::Null {
        reader.peek()?;
    }
    Ok(element)
}

pub(super) struct Reader {
    pub(super) buffer: Vec<u16>,
    pub(super) pos: usize,
    pub(super) line_number: usize,
    pub(super) line_start: usize,
    pub(super) lenient: bool,
    peeked: Option<Token>,
    pub(super) stack: Vec<u8>,
    pub(super) names: Vec<Option<String>>,
    pub(super) indices: Vec<i32>,
}

enum Open {
    Array(Vec<JsonElement>),
    Object(Vec<(String, JsonElement)>, Option<String>),
}

impl Reader {
    fn new(text: &str, lenient: bool) -> Reader {
        let buffer: Vec<u16> = if text.is_ascii() {
            text.bytes().map(u16::from).collect()
        } else {
            text.encode_utf16().collect()
        };
        let skip = usize::from(buffer.first() == Some(&BYTE_ORDER_MARK));
        Reader {
            buffer,
            pos: skip,
            line_number: 0,
            line_start: skip,
            lenient,
            peeked: None,
            stack: vec![EMPTY_DOCUMENT],
            names: vec![None],
            indices: vec![0],
        }
    }

    fn read_element(&mut self, first: Token) -> Result<JsonElement, JsonError> {
        let mut open: Vec<Open> = Vec::new();
        let mut token = first;
        loop {
            let value = match token {
                Token::BeginArray => {
                    self.begin(EMPTY_ARRAY)?;
                    open.push(Open::Array(Vec::new()));
                    None
                }
                Token::BeginObject => {
                    self.begin(EMPTY_OBJECT)?;
                    open.push(Open::Object(Vec::new(), None));
                    None
                }
                terminal => Some(self.terminal(terminal)?),
            };
            let mut value = value;
            loop {
                if let Some(element) = value.take() {
                    match open.last_mut() {
                        None => return Ok(element),
                        Some(Open::Array(elements)) => elements.push(element),
                        Some(Open::Object(members, name)) => {
                            JsonElement::insert(
                                members,
                                name.take().expect("a member value follows its name"),
                                element,
                            );
                        }
                    }
                }
                let next = self.peek()?;
                if matches!(next, Token::EndArray | Token::EndObject) {
                    self.end();
                    value = Some(
                        match open.pop().expect("an end token closes an open value") {
                            Open::Array(elements) => JsonElement::Array(elements),
                            Open::Object(members, _) => JsonElement::Object(members),
                        },
                    );
                    continue;
                }
                if let Some(Open::Object(_, name)) = open.last_mut() {
                    let Token::Name(quoting) = next else {
                        unreachable!("an object member starts with its name");
                    };
                    *name = Some(self.next_name(quoting)?);
                    token = self.peek()?;
                } else {
                    token = next;
                }
                break;
            }
        }
    }

    fn terminal(&mut self, token: Token) -> Result<JsonElement, JsonError> {
        self.peeked = None;
        let element = match token {
            Token::Quoted(single) => JsonElement::String(self.quoted(single)?),
            Token::Unquoted => JsonElement::String(self.unquoted()?),
            Token::Number(length) => {
                let text = ascii_text(&self.buffer[self.pos..self.pos + length]);
                self.pos += length;
                JsonElement::Number(text)
            }
            Token::True => JsonElement::Bool(true),
            Token::False => JsonElement::Bool(false),
            Token::Null => JsonElement::Null,
            _ => unreachable!("only terminal tokens are read as values"),
        };
        *self
            .indices
            .last_mut()
            .expect("the document scope is never popped") += 1;
        Ok(element)
    }

    fn next_name(&mut self, quoting: Quoting) -> Result<String, JsonError> {
        self.peeked = None;
        let name = match quoting {
            Quoting::Double => self.quoted(false)?,
            Quoting::Single => self.quoted(true)?,
            Quoting::Bare => self.unquoted()?,
        };
        *self
            .names
            .last_mut()
            .expect("a name belongs to an open object") = Some(name.clone());
        Ok(name)
    }

    fn begin(&mut self, scope: u8) -> Result<(), JsonError> {
        if self.stack.len() > NESTING_LIMIT {
            return Err(JsonError::Malformed(format!(
                "Nesting limit {NESTING_LIMIT} reached{}",
                self.location()
            )));
        }
        self.stack.push(scope);
        self.names.push(None);
        self.indices.push(0);
        self.peeked = None;
        Ok(())
    }

    fn end(&mut self) {
        self.stack.pop();
        self.names.pop();
        self.indices.pop();
        *self
            .indices
            .last_mut()
            .expect("the document scope is never popped") += 1;
        self.peeked = None;
    }

    fn peek(&mut self) -> Result<Token, JsonError> {
        if let Some(token) = self.peeked {
            return Ok(token);
        }
        let token = self.do_peek()?;
        self.peeked = Some(token);
        Ok(token)
    }

    fn set_top(&mut self, scope: u8) {
        *self
            .stack
            .last_mut()
            .expect("the document scope is never popped") = scope;
    }

    fn do_peek(&mut self) -> Result<Token, JsonError> {
        let peek_stack = *self
            .stack
            .last()
            .expect("the document scope is never popped");
        match peek_stack {
            EMPTY_ARRAY => self.set_top(NONEMPTY_ARRAY),
            NONEMPTY_ARRAY => match self.next_non_whitespace(true)? {
                Some(b',') => {}
                Some(b';') => self.check_lenient()?,
                Some(b']') => return Ok(Token::EndArray),
                _ => return Err(self.syntax_error("Unterminated array")),
            },
            EMPTY_OBJECT | NONEMPTY_OBJECT => return self.peek_name(peek_stack),
            DANGLING_NAME => {
                self.set_top(NONEMPTY_OBJECT);
                match self.next_non_whitespace(true)? {
                    Some(b':') => {}
                    Some(b'=') => {
                        self.check_lenient()?;
                        if self.buffer.get(self.pos) == Some(&u16::from(b'>')) {
                            self.pos += 1;
                        }
                    }
                    _ => return Err(self.syntax_error("Expected ':'")),
                }
            }
            EMPTY_DOCUMENT => {
                if self.lenient {
                    self.consume_non_execute_prefix()?;
                }
                self.set_top(NONEMPTY_DOCUMENT);
            }
            _ => match self.next_non_whitespace(false)? {
                None => return Ok(Token::End),
                Some(_) => {
                    self.check_lenient()?;
                    self.pos -= 1;
                }
            },
        }
        self.peek_value(peek_stack)
    }

    fn peek_name(&mut self, peek_stack: u8) -> Result<Token, JsonError> {
        self.set_top(DANGLING_NAME);
        if peek_stack == NONEMPTY_OBJECT {
            match self.next_non_whitespace(true)? {
                Some(b',') => {}
                Some(b';') => self.check_lenient()?,
                Some(b'}') => return Ok(Token::EndObject),
                _ => return Err(self.syntax_error("Unterminated object")),
            }
        }
        match self.next_non_whitespace(true)? {
            Some(b'"') => Ok(Token::Name(Quoting::Double)),
            Some(b'\'') => {
                self.check_lenient()?;
                Ok(Token::Name(Quoting::Single))
            }
            Some(b'}') if peek_stack != NONEMPTY_OBJECT => Ok(Token::EndObject),
            Some(b'}') => Err(self.syntax_error("Expected name")),
            _ => {
                self.check_lenient()?;
                self.pos -= 1;
                if self.is_literal(self.buffer[self.pos])? {
                    return Ok(Token::Name(Quoting::Bare));
                }
                Err(self.syntax_error("Expected name"))
            }
        }
    }

    fn peek_value(&mut self, peek_stack: u8) -> Result<Token, JsonError> {
        match self.next_non_whitespace(true)? {
            Some(b'"') => Ok(Token::Quoted(false)),
            Some(b'\'') => {
                self.check_lenient()?;
                Ok(Token::Quoted(true))
            }
            Some(b'[') => Ok(Token::BeginArray),
            Some(b']') if peek_stack == EMPTY_ARRAY => Ok(Token::EndArray),
            Some(b']' | b',' | b';')
                if peek_stack != EMPTY_ARRAY && peek_stack != NONEMPTY_ARRAY =>
            {
                Err(self.syntax_error("Unexpected value"))
            }
            Some(b']' | b',' | b';') => {
                self.check_lenient()?;
                self.pos -= 1;
                Ok(Token::Null)
            }
            Some(b'{') => Ok(Token::BeginObject),
            _ => {
                self.pos -= 1;
                if let Some(token) = self.peek_keyword()? {
                    return Ok(token);
                }
                if let Some(token) = self.peek_number()? {
                    return Ok(token);
                }
                if !self.is_literal(self.buffer[self.pos])? {
                    return Err(self.syntax_error("Expected value"));
                }
                self.check_lenient()?;
                Ok(Token::Unquoted)
            }
        }
    }
}
