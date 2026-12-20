use std::collections::HashMap;
use std::sync::Arc;

use super::ty::Ty;

#[derive(Debug)]
pub enum Shape {
    Any,
    Str,
    Int,
    Id,
    Ref(Ty),
    List(Arc<Shape>),
    Map(Arc<Shape>, Arc<Shape>),
    Fields(Vec<Field>),
    Or(Arc<Shape>, Arc<Shape>),
    And(Vec<Arc<Shape>>),
    Choice(Choice),
    Hook(Hook, Arc<Shape>),
}

#[derive(Debug)]
pub struct Field {
    pub name: String,
    pub required: bool,
    pub shape: Arc<Shape>,
}

#[derive(Debug)]
pub struct Choice {
    pub key: String,
    pub namespaced: bool,
    pub options: Options,
}

#[derive(Debug)]
pub enum Options {
    Registry(Registry),
    Listed(Vec<(String, Arc<Shape>)>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Registry {
    Entities,
    BlockEntities,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hook {
    ItemNames99,
    ItemNames704,
    ItemNames705,
    Objective,
    PlainItemId,
}

#[derive(Debug)]
pub enum Change {
    Clear(Registry),
    Put(Registry, String, Arc<Shape>),
    Remove(Registry, String),
    Rename(Registry, String, String),
    Type(Ty, Arc<Shape>),
}

#[derive(Debug)]
pub struct Delta {
    pub key: u32,
    pub changes: Vec<Change>,
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Word(String),
    Punct(char),
    End,
}

struct Parser {
    tokens: Vec<(Token, usize)>,
    at: usize,
    lets: HashMap<String, Arc<Shape>>,
}

pub fn parse(text: &str) -> Result<Vec<Delta>, String> {
    let mut parser = Parser {
        tokens: tokenize(text)?,
        at: 0,
        lets: HashMap::new(),
    };
    let mut deltas: Vec<Delta> = Vec::new();
    while parser.at < parser.tokens.len() {
        if parser.eat(&Token::End) {
            continue;
        }
        let line = parser.line();
        let keyword = parser.word()?;
        let change = match keyword.as_str() {
            "schema" => {
                let key = schema_key(&parser.word()?).ok_or_else(|| {
                    format!("line {line}: a schema needs a version like 1451 or 1451.3")
                })?;
                if deltas.last().is_some_and(|last| last.key >= key) {
                    return Err(format!(
                        "line {line}: schemas must come in increasing order"
                    ));
                }
                deltas.push(Delta {
                    key,
                    changes: Vec::new(),
                });
                None
            }
            "let" => {
                let name = parser.word()?;
                parser.expect('=')?;
                let shape = parser.shape()?;
                parser.lets.insert(name, shape);
                None
            }
            "type" => {
                let name = parser.word()?;
                let ty =
                    Ty::named(&name).ok_or_else(|| format!("line {line}: unknown type {name}"))?;
                parser.expect('=')?;
                Some(Change::Type(ty, parser.shape()?))
            }
            "entity" | "block_entity" => {
                let registry = registry(&keyword);
                let id = parser.word()?;
                let shape = if parser.eat(&Token::Punct('=')) {
                    parser.shape()?
                } else {
                    Arc::new(Shape::Any)
                };
                Some(Change::Put(registry, id, shape))
            }
            "remove" => {
                let registry = registry(&parser.word()?);
                Some(Change::Remove(registry, parser.word()?))
            }
            "rename" => {
                let registry = registry(&parser.word()?);
                let old = parser.word()?;
                if parser.word()? != "to" {
                    return Err(format!("line {line}: rename needs 'to'"));
                }
                Some(Change::Rename(registry, old, parser.word()?))
            }
            "clear" => Some(Change::Clear(match parser.word()?.as_str() {
                "entities" => Registry::Entities,
                "block_entities" => Registry::BlockEntities,
                other => return Err(format!("line {line}: cannot clear {other}")),
            })),
            other => return Err(format!("line {line}: unknown statement {other}")),
        };
        if let Some(change) = change {
            deltas
                .last_mut()
                .ok_or_else(|| format!("line {line}: a change before the first schema"))?
                .changes
                .push(change);
        }
        if !parser.eat(&Token::End) {
            return Err(format!(
                "line {}: expected the end of the line",
                parser.line()
            ));
        }
    }
    Ok(deltas)
}

fn registry(word: &str) -> Registry {
    if word.starts_with("block_entit") {
        Registry::BlockEntities
    } else {
        Registry::Entities
    }
}

fn schema_key(word: &str) -> Option<u32> {
    let (version, sub) = word.split_once('.').unwrap_or((word, "0"));
    let sub: u32 = sub.parse().ok()?;
    (sub < 10).then_some(version.parse::<u32>().ok()? * 10 + sub)
}

fn tokenize(text: &str) -> Result<Vec<(Token, usize)>, String> {
    let mut tokens = Vec::new();
    let mut depth = 0usize;
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let mut chars = raw.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '#' => break,
                c if c.is_whitespace() => {}
                '"' => {
                    let word: String = chars.by_ref().take_while(|&c| c != '"').collect();
                    tokens.push((Token::Word(word), line));
                }
                '(' | '[' | '{' => {
                    depth += 1;
                    tokens.push((Token::Punct(c), line));
                }
                ')' | ']' | '}' => {
                    depth = depth
                        .checked_sub(1)
                        .ok_or_else(|| format!("line {line}: unmatched {c}"))?;
                    tokens.push((Token::Punct(c), line));
                }
                ',' | '|' | '&' | '=' | '!' => tokens.push((Token::Punct(c), line)),
                c if word_char(c) => {
                    let mut word = String::from(c);
                    while let Some(&next) = chars.peek().filter(|&&next| word_char(next)) {
                        word.push(next);
                        chars.next();
                    }
                    tokens.push((Token::Word(word), line));
                }
                other => return Err(format!("line {line}: unexpected {other}")),
            }
        }
        if depth == 0 && tokens.last().is_some_and(|(token, _)| *token != Token::End) {
            tokens.push((Token::End, line));
        }
    }
    if depth != 0 {
        return Err("the file ends inside brackets".to_owned());
    }
    Ok(tokens)
}

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '/' | '.' | '-' | '$')
}

impl Parser {
    fn line(&self) -> usize {
        self.tokens
            .get(self.at)
            .or(self.tokens.last())
            .map_or(0, |(_, line)| *line)
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at).map(|(token, _)| token)
    }

    fn eat(&mut self, token: &Token) -> bool {
        let found = self.peek() == Some(token);
        if found {
            self.at += 1;
        }
        found
    }

    fn expect(&mut self, c: char) -> Result<(), String> {
        if self.eat(&Token::Punct(c)) {
            Ok(())
        } else {
            Err(format!("line {}: expected {c}", self.line()))
        }
    }

    fn word(&mut self) -> Result<String, String> {
        match self.peek() {
            Some(Token::Word(word)) => {
                let word = word.clone();
                self.at += 1;
                Ok(word)
            }
            _ => Err(format!("line {}: expected a name", self.line())),
        }
    }

    fn shape(&mut self) -> Result<Arc<Shape>, String> {
        let first = self.conjunction()?;
        if self.eat(&Token::Punct('|')) {
            Ok(Arc::new(Shape::Or(first, self.shape()?)))
        } else {
            Ok(first)
        }
    }

    fn conjunction(&mut self) -> Result<Arc<Shape>, String> {
        let mut parts = vec![self.atom()?];
        while self.eat(&Token::Punct('&')) {
            parts.push(self.atom()?);
        }
        Ok(if parts.len() == 1 {
            parts.remove(0)
        } else {
            Arc::new(Shape::And(parts))
        })
    }

    fn atom(&mut self) -> Result<Arc<Shape>, String> {
        let line = self.line();
        if self.eat(&Token::Punct('[')) {
            let element = self.shape()?;
            self.expect(']')?;
            return Ok(Arc::new(Shape::List(element)));
        }
        if self.eat(&Token::Punct('{')) {
            let first = self.shape()?;
            let shape = if self.eat(&Token::Punct('=')) {
                Shape::Map(first, self.shape()?)
            } else {
                Shape::Map(Arc::new(Shape::Str), first)
            };
            self.expect('}')?;
            return Ok(Arc::new(shape));
        }
        if self.eat(&Token::Punct('(')) {
            let mut fields = Vec::new();
            loop {
                let name = self.word()?;
                let required = self.eat(&Token::Punct('!'));
                fields.push(Field {
                    name,
                    required,
                    shape: self.shape()?,
                });
                if !self.eat(&Token::Punct(',')) {
                    break;
                }
            }
            self.expect(')')?;
            return Ok(Arc::new(Shape::Fields(fields)));
        }
        let word = self.word()?;
        if let Some(name) = word.strip_prefix('$') {
            return self
                .lets
                .get(name)
                .cloned()
                .ok_or_else(|| format!("line {line}: no shape named {name}"));
        }
        Ok(Arc::new(match word.as_str() {
            "any" => Shape::Any,
            "string" => Shape::Str,
            "int" => Shape::Int,
            "id" => Shape::Id,
            "choice" => self.choice()?,
            "hook" => {
                let hook = match self.word()?.as_str() {
                    "item_names_99" => Hook::ItemNames99,
                    "item_names_704" => Hook::ItemNames704,
                    "item_names_705" => Hook::ItemNames705,
                    "objective" => Hook::Objective,
                    "plain_item_id" => Hook::PlainItemId,
                    other => return Err(format!("line {line}: unknown hook {other}")),
                };
                Shape::Hook(hook, self.atom()?)
            }
            name => Shape::Ref(
                Ty::named(name).ok_or_else(|| format!("line {line}: unknown type {name}"))?,
            ),
        }))
    }

    fn choice(&mut self) -> Result<Shape, String> {
        let line = self.line();
        let key = self.word()?;
        let namespaced = match self.word()?.as_str() {
            "string" => false,
            "id" => true,
            other => {
                return Err(format!(
                    "line {line}: a choice key is string or id, not {other}"
                ));
            }
        };
        let options = if self.eat(&Token::Punct('{')) {
            let mut listed = Vec::new();
            loop {
                let name = self.word()?;
                listed.push((name, self.shape()?));
                if !self.eat(&Token::Punct(',')) {
                    break;
                }
            }
            self.expect('}')?;
            Options::Listed(listed)
        } else {
            match self.word()?.as_str() {
                "entities" => Options::Registry(Registry::Entities),
                "block_entities" => Options::Registry(Registry::BlockEntities),
                other => return Err(format!("line {line}: unknown choice options {other}")),
            }
        };
        Ok(Shape::Choice(Choice {
            key,
            namespaced,
            options,
        }))
    }
}
