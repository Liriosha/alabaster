use std::collections::HashMap;
use std::sync::Arc;

use crate::reader::StringReader;

pub type NodeId = usize;

pub const ROOT: NodeId = 0;
const SEPARATOR: char = ' ';

#[derive(Debug, Clone)]
pub enum Kind<P> {
    Root,
    Literal(String),
    Argument { name: Arc<str>, parser: P },
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Flags {
    pub level: u8,
    pub executable: bool,
    pub fork: bool,
    pub modifier: bool,
}

#[derive(Debug)]
pub struct Node<P> {
    pub kind: Kind<P>,
    pub flags: Flags,
    pub redirect: Option<NodeId>,
    children: Vec<NodeId>,
    literals: HashMap<String, NodeId>,
    arguments: Vec<NodeId>,
}

impl<P> Node<P> {
    pub fn name(&self) -> &str {
        match &self.kind {
            Kind::Root => "",
            Kind::Literal(literal) => literal,
            Kind::Argument { name, .. } => name,
        }
    }

    pub fn usage_text(&self) -> String {
        match &self.kind {
            Kind::Root => String::new(),
            Kind::Literal(literal) => literal.clone(),
            Kind::Argument { name, .. } => format!("<{name}>"),
        }
    }

    pub fn children(&self) -> &[NodeId] {
        &self.children
    }
}

#[derive(Debug)]
pub struct Tree<P> {
    nodes: Vec<Node<P>>,
}

impl<P> Default for Tree<P> {
    fn default() -> Tree<P> {
        Tree {
            nodes: vec![Node {
                kind: Kind::Root,
                flags: Flags::default(),
                redirect: None,
                children: Vec::new(),
                literals: HashMap::new(),
                arguments: Vec::new(),
            }],
        }
    }
}

impl<P> Tree<P> {
    pub fn add(&mut self, parent: NodeId, kind: Kind<P>, flags: Flags) -> NodeId {
        let id = self.nodes.len();
        let node = Node {
            kind,
            flags,
            redirect: None,
            children: Vec::new(),
            literals: HashMap::new(),
            arguments: Vec::new(),
        };
        let parent = &mut self.nodes[parent];
        match &node.kind {
            Kind::Root => panic!("the root can't be a child"),
            Kind::Literal(literal) => {
                parent.literals.insert(literal.clone(), id);
            }
            Kind::Argument { .. } => parent.arguments.push(id),
        }
        parent.children.push(id);
        self.nodes.push(node);
        id
    }

    pub fn set_redirect(&mut self, node: NodeId, target: NodeId) {
        self.nodes[node].redirect = Some(target);
    }

    pub fn node(&self, id: NodeId) -> &Node<P> {
        &self.nodes[id]
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn child(&self, parent: NodeId, name: &str) -> Option<NodeId> {
        self.nodes[parent]
            .children
            .iter()
            .copied()
            .find(|&child| self.nodes[child].name() == name)
    }

    pub fn find(&self, path: &[&str]) -> Option<NodeId> {
        path.iter()
            .try_fold(ROOT, |node, name| self.child(node, name))
    }

    pub fn relevant_nodes(&self, parent: NodeId, input: &StringReader) -> &[NodeId] {
        let node = &self.nodes[parent];
        if node.literals.is_empty() {
            return &node.arguments;
        }
        let remaining = input.remaining();
        let end = remaining.find(SEPARATOR).unwrap_or(remaining.len());
        match node.literals.get(&remaining[..end]) {
            Some(literal) => std::slice::from_ref(literal),
            None => &node.arguments,
        }
    }

    pub fn path(&self, target: NodeId) -> Vec<String> {
        let mut found = Vec::new();
        let mut current = Vec::new();
        self.find_path(ROOT, target, &mut current, &mut found);
        found
    }

    fn find_path(
        &self,
        node: NodeId,
        target: NodeId,
        current: &mut Vec<NodeId>,
        found: &mut Vec<String>,
    ) -> bool {
        if node == target {
            *found = current
                .iter()
                .map(|&id| self.nodes[id].name().to_owned())
                .collect();
            return true;
        }
        for &child in &self.nodes[node].children {
            current.push(child);
            if self.find_path(child, target, current, found) {
                return true;
            }
            current.pop();
        }
        false
    }
}
