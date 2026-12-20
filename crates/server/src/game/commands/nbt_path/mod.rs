mod collection;
mod edit;
mod locate;
pub(super) mod stored;

use calcite_brigadier::{BuiltIn, StringReader, SyntaxError};
use calcite_java::character::utf16_len;
pub(in crate::game) use calcite_nbt::compounds_match;
use calcite_nbt::{Compound, Tag};

use super::arguments::parse_compound;
use super::message::{CommandError, Message, failure, failure_at, runtime_exception, string};

const INVALID_NODE: &str = "arguments.nbtpath.node.invalid";
const NOTHING_FOUND: &str = "arguments.nbtpath.nothing_found";
const TOO_DEEP: &str = "arguments.nbtpath.too_deep";
const INDEX_OUT_OF_BOUNDS: &str = "java.lang.ArrayIndexOutOfBoundsException";
const EMPTY_LAST_NODE: &str = "Index -1 out of bounds for length 0";
const SEPARATOR: char = '.';
const MAX_DEPTH: usize = 512;

#[derive(Clone, Debug, PartialEq)]
pub struct NbtPath {
    original: String,
    nodes: Vec<Node>,
    ends: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    AllElements,
    Child(String),
    Index(i32),
    MatchElement(Compound),
    MatchObject(String, Compound),
    MatchRoot(Compound),
}

pub enum Failure {
    Syntax(CommandError),
    Thrown(String),
}

impl From<CommandError> for Failure {
    fn from(error: CommandError) -> Failure {
        Failure::Syntax(error)
    }
}

pub enum Slot<'t> {
    Live(&'t mut Tag),
    Copy(Tag),
}

impl Slot<'_> {
    pub fn tag(&self) -> &Tag {
        match self {
            Slot::Live(tag) => tag,
            Slot::Copy(tag) => tag,
        }
    }
}

impl NbtPath {
    pub fn parse(reader: &mut StringReader) -> Result<NbtPath, CommandError> {
        NbtPath::read(reader).map_err(|failure| match failure {
            Failure::Syntax(error) => error,
            Failure::Thrown(message) => {
                SyntaxError::at(Message::from(BuiltIn::ParseException { message }), reader)
            }
        })
    }

    pub fn read(reader: &mut StringReader) -> Result<NbtPath, Failure> {
        let start = reader.cursor();
        let mut nodes = Vec::new();
        let mut ends = Vec::new();
        while reader.peek().is_some_and(|c| c != ' ') {
            nodes.push(parse_node(reader, nodes.is_empty())?);
            ends.push(reader.cursor() - start);
            if reader
                .peek()
                .is_some_and(|next| !matches!(next, ' ' | '[' | '{'))
            {
                reader.expect::<Message>(SEPARATOR)?;
            }
        }
        if let Some(last) = nodes.iter().rposition(|node| *node == Node::AllElements) {
            let end = ends[last];
            for (node, slot) in nodes.iter().zip(ends.iter_mut()) {
                if *node == Node::AllElements {
                    *slot = end;
                }
            }
        }
        Ok(NbtPath {
            original: reader.string()[start..reader.cursor()].to_owned(),
            nodes,
            ends,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.original
    }

    pub fn below_child(&self, key: &str) -> bool {
        self.nodes.len() > 1 && matches!(&self.nodes[0], Node::Child(name) if name == key)
    }

    pub fn children_only(&self) -> bool {
        self.nodes.iter().all(|node| matches!(node, Node::Child(_)))
    }

    pub fn root_key(&self) -> Option<&str> {
        match self.nodes.first()? {
            Node::Child(key) | Node::MatchObject(key, _) => Some(key),
            _ => None,
        }
    }

    fn not_found(&self, node: usize) -> CommandError {
        failure(
            NOTHING_FOUND,
            vec![string(&self.original[..self.ends[node]])],
        )
    }

    fn last_node(&self) -> Result<&Node, CommandError> {
        self.nodes
            .last()
            .ok_or_else(|| runtime_exception(INDEX_OUT_OF_BOUNDS, EMPTY_LAST_NODE.to_owned()))
    }

    fn check_depth(&self, tag: &Tag) -> Result<(), CommandError> {
        check_depth(tag, self.nodes.len())
    }
}

pub fn check_depth(tag: &Tag, depth: usize) -> Result<(), CommandError> {
    if too_deep(tag, depth) {
        return Err(failure(TOO_DEEP, Vec::new()));
    }
    Ok(())
}

fn too_deep(tag: &Tag, depth: usize) -> bool {
    if depth >= MAX_DEPTH {
        return true;
    }
    match tag {
        Tag::Compound(compound) => compound.iter().any(|(_, child)| too_deep(child, depth + 1)),
        Tag::List(list) => list.iter().any(|child| too_deep(child, depth + 1)),
        _ => false,
    }
}

fn parse_node(reader: &mut StringReader, first: bool) -> Result<Node, Failure> {
    match reader.peek() {
        Some('"' | '\'') => {
            let name = reader.read_string::<Message>()?;
            Ok(object_node(reader, name)?)
        }
        Some('[') => {
            reader.skip();
            match reader.peek() {
                None => {
                    let length = utf16_len(reader.string());
                    Err(Failure::Thrown(format!(
                        "Index {length} out of bounds for length {length}"
                    )))
                }
                Some('{') => {
                    let pattern = parse_compound(reader)?;
                    reader.expect::<Message>(']')?;
                    Ok(Node::MatchElement(pattern))
                }
                Some(']') => {
                    reader.skip();
                    Ok(Node::AllElements)
                }
                Some(_) => {
                    let index = reader.read_int::<Message>()?;
                    reader.expect::<Message>(']')?;
                    Ok(Node::Index(index))
                }
            }
        }
        Some('{') if !first => Err(failure_at(INVALID_NODE, Vec::new(), reader).into()),
        Some('{') => Ok(Node::MatchRoot(parse_compound(reader)?)),
        _ => {
            let start = reader.cursor();
            while reader.peek().is_some_and(allowed_in_name) {
                reader.skip();
            }
            if reader.cursor() == start {
                return Err(failure_at(INVALID_NODE, Vec::new(), reader).into());
            }
            let name = reader.string()[start..reader.cursor()].to_owned();
            Ok(object_node(reader, name)?)
        }
    }
}

fn object_node(reader: &mut StringReader, name: String) -> Result<Node, CommandError> {
    if name.is_empty() {
        return Err(failure_at(INVALID_NODE, Vec::new(), reader));
    }
    if reader.peek() == Some('{') {
        return Ok(Node::MatchObject(name, parse_compound(reader)?));
    }
    Ok(Node::Child(name))
}

fn allowed_in_name(c: char) -> bool {
    !matches!(c, ' ' | '"' | '\'' | '[' | ']' | '.' | '{' | '}')
}

fn matches(pattern: &Compound, actual: &Tag) -> bool {
    match actual {
        Tag::Compound(actual) => compounds_match(pattern, actual),
        _ => false,
    }
}
