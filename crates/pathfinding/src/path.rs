use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::node::Node;

#[derive(Debug, PartialEq)]
pub struct PathDebug {
    pub serial: u64,
    pub open_set: Vec<Node>,
    pub closed_set: Vec<Node>,
    pub targets: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    nodes: Vec<Node>,
    next_node_index: usize,
    target: [i32; 3],
    dist_to_target: f32,
    reached: bool,
    debug: Option<Arc<PathDebug>>,
    id: u64,
}

impl Path {
    pub fn new(nodes: Vec<Node>, target: [i32; 3], reached: bool) -> Path {
        static IDS: AtomicU64 = AtomicU64::new(1);
        let dist_to_target = nodes
            .last()
            .map_or(f32::MAX, |node| node.distance_manhattan(target));
        Path {
            nodes,
            next_node_index: 0,
            target,
            dist_to_target,
            reached,
            debug: None,
            id: IDS.fetch_add(1, Ordering::Relaxed),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn debug(&self) -> Option<&PathDebug> {
        self.debug.as_deref()
    }

    pub(crate) fn with_debug(self, mut debug: PathDebug) -> Path {
        static SERIAL: AtomicU64 = AtomicU64::new(1);
        debug.serial = SERIAL.fetch_add(1, Ordering::Relaxed);
        Path {
            debug: Some(Arc::new(debug)),
            ..self
        }
    }

    pub fn advance(&mut self) {
        self.next_node_index += 1;
    }

    pub fn not_started(&self) -> bool {
        self.next_node_index == 0
    }

    pub fn is_done(&self) -> bool {
        self.next_node_index >= self.nodes.len()
    }

    pub fn end_node(&self) -> Option<&Node> {
        self.nodes.last()
    }

    pub fn node(&self, index: usize) -> &Node {
        &self.nodes[index]
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn truncate_nodes(&mut self, index: usize) {
        self.nodes.truncate(index);
    }

    pub fn replace_node(&mut self, index: usize, node: Node) {
        self.nodes[index] = node;
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn next_node_index(&self) -> usize {
        self.next_node_index
    }

    pub fn set_next_node_index(&mut self, index: usize) {
        self.next_node_index = index;
    }

    pub fn entity_pos_at_node(&self, width: f32, index: usize) -> [f64; 3] {
        let node = &self.nodes[index];
        let offset = f64::from((width + 1.0) as i32) * 0.5;
        [
            f64::from(node.x) + offset,
            f64::from(node.y),
            f64::from(node.z) + offset,
        ]
    }

    pub fn node_pos(&self, index: usize) -> [i32; 3] {
        self.nodes[index].position()
    }

    pub fn next_entity_pos(&self, width: f32) -> [f64; 3] {
        self.entity_pos_at_node(width, self.next_node_index)
    }

    pub fn next_node_pos(&self) -> [i32; 3] {
        self.node_pos(self.next_node_index)
    }

    pub fn next_node(&self) -> &Node {
        &self.nodes[self.next_node_index]
    }

    pub fn previous_node(&self) -> Option<&Node> {
        self.next_node_index
            .checked_sub(1)
            .map(|index| &self.nodes[index])
    }

    pub fn same_as(&self, other: Option<&Path>) -> bool {
        other.is_some_and(|other| {
            self.nodes.len() == other.nodes.len()
                && self
                    .nodes
                    .iter()
                    .zip(&other.nodes)
                    .all(|(mine, theirs)| mine.position() == theirs.position())
        })
    }

    pub fn can_reach(&self) -> bool {
        self.reached
    }

    pub fn target(&self) -> [i32; 3] {
        self.target
    }

    pub fn dist_to_target(&self) -> f32 {
        self.dist_to_target
    }
}
