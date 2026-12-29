use std::ops::Deref;
use std::rc::Rc;
use std::sync::Arc;

use crate::tree::NodeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StringRange {
    pub start: usize,
    pub end: usize,
}

impl StringRange {
    pub fn at(position: usize) -> StringRange {
        StringRange {
            start: position,
            end: position,
        }
    }

    pub fn between(start: usize, end: usize) -> StringRange {
        StringRange { start, end }
    }

    pub fn encompassing(a: StringRange, b: StringRange) -> StringRange {
        StringRange {
            start: a.start.min(b.start),
            end: a.end.max(b.end),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    pub fn get<'a>(&self, text: &'a str) -> &'a str {
        &text[self.start..self.end]
    }
}

#[derive(Debug, Clone)]
pub struct ParsedArgument<V> {
    pub range: StringRange,
    pub value: V,
}

#[derive(Debug, Clone, Copy)]
pub struct ParsedNode {
    pub node: NodeId,
    pub range: StringRange,
}

pub type Arguments<V> = Vec<(Arc<str>, Rc<ParsedArgument<V>>)>;

#[derive(Debug)]
pub struct ContextBuilder<S, V> {
    pub source: S,
    pub root: NodeId,
    pub arguments: Arguments<V>,
    pub nodes: Vec<ParsedNode>,
    pub command: Option<NodeId>,
    pub child: Option<Box<ContextBuilder<S, V>>>,
    pub range: StringRange,
    pub modifier: Option<NodeId>,
    pub forks: bool,
}

impl<S: Clone, V: Clone> ContextBuilder<S, V> {
    pub fn new(source: S, root: NodeId, start: usize) -> ContextBuilder<S, V> {
        ContextBuilder {
            source,
            root,
            arguments: Vec::new(),
            nodes: Vec::new(),
            command: None,
            child: None,
            range: StringRange::at(start),
            modifier: None,
            forks: false,
        }
    }

    pub fn with_argument(&mut self, name: &Arc<str>, argument: ParsedArgument<V>) {
        let argument = Rc::new(argument);
        match self.arguments.iter_mut().find(|(key, _)| key == name) {
            Some((_, slot)) => *slot = argument,
            None => self.arguments.push((Arc::clone(name), argument)),
        }
    }

    pub fn with_node(&mut self, node: NodeId, range: StringRange, modifier: bool, fork: bool) {
        self.nodes.push(ParsedNode { node, range });
        self.range = StringRange::encompassing(self.range, range);
        self.modifier = modifier.then_some(node);
        self.forks = fork;
    }

    pub fn copy(&self) -> ContextBuilder<S, V> {
        ContextBuilder {
            source: self.source.clone(),
            root: self.root,
            arguments: self.arguments.clone(),
            nodes: self.nodes.clone(),
            command: self.command,
            child: self.child.as_ref().map(|child| Box::new(child.copy())),
            range: self.range,
            modifier: None,
            forks: self.forks,
        }
    }

    pub fn last_child(&self) -> &ContextBuilder<S, V> {
        let mut result = self;
        while let Some(child) = &result.child {
            result = child;
        }
        result
    }

    pub fn build(&self, input: &Rc<str>) -> Context<S, V> {
        Context {
            source: self.source.clone(),
            data: Rc::new(ContextData {
                input: Rc::clone(input),
                arguments: self
                    .arguments
                    .iter()
                    .map(|(name, argument)| (Arc::clone(name), ParsedArgument::clone(argument)))
                    .collect(),
                command: self.command,
                root: self.root,
                nodes: self.nodes.as_slice().into(),
                range: self.range,
                child: self.child.as_ref().map(|child| Rc::new(child.build(input))),
                modifier: self.modifier,
                forks: self.forks,
            }),
        }
    }
}

#[derive(Debug)]
pub struct Context<S, V> {
    pub source: S,
    data: Rc<ContextData<S, V>>,
}

#[derive(Debug)]
#[repr(C)]
pub struct ContextData<S, V> {
    pub modifier: Option<NodeId>,
    pub forks: bool,
    pub command: Option<NodeId>,
    pub arguments: Rc<[(Arc<str>, ParsedArgument<V>)]>,
    pub input: Rc<str>,
    pub root: NodeId,
    pub nodes: Rc<[ParsedNode]>,
    pub range: StringRange,
    pub child: Option<Rc<Context<S, V>>>,
}

impl<S: Clone, V> Clone for Context<S, V> {
    fn clone(&self) -> Context<S, V> {
        self.copy_for(self.source.clone())
    }
}

impl<S, V> Deref for Context<S, V> {
    type Target = ContextData<S, V>;

    fn deref(&self) -> &ContextData<S, V> {
        &self.data
    }
}

impl<S, V> Context<S, V> {
    pub fn copy_for(&self, source: S) -> Context<S, V> {
        Context {
            source,
            data: Rc::clone(&self.data),
        }
    }
}

impl<S: Clone, V> Context<S, V> {
    pub fn argument(&self, name: &str) -> Option<&ParsedArgument<V>> {
        self.arguments
            .iter()
            .find(|(key, _)| **key == *name)
            .map(|(_, argument)| argument)
    }

    pub fn last_child(&self) -> &Context<S, V> {
        let mut result = self;
        while let Some(child) = &result.child {
            result = child;
        }
        result
    }
}

#[derive(Debug)]
pub struct ContextChain<S, V> {
    pub modifiers: Vec<Context<S, V>>,
    pub executable: Context<S, V>,
}

impl<S: Clone, V> ContextChain<S, V> {
    pub fn flatten(root: Context<S, V>) -> Option<ContextChain<S, V>> {
        let mut modifiers = Vec::new();
        let mut current = root;
        loop {
            match current.child.clone() {
                Some(child) => {
                    modifiers.push(current);
                    current = Rc::unwrap_or_clone(child);
                }
                None => {
                    current.command?;
                    return Some(ContextChain {
                        modifiers,
                        executable: current,
                    });
                }
            }
        }
    }
}
