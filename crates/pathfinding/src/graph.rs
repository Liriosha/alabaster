use crate::heap::BinaryHeap;
use crate::node::{NO_NODE, Node, Nodes};
use crate::path::Path;

const CLOSEST_LIMIT: f32 = 10000.0;

pub struct NodeGraph {
    nodes: Nodes,
    adjacency: Vec<u32>,
    open: BinaryHeap,
}

impl NodeGraph {
    pub fn new(positions: &[[i32; 3]], adjacency: &[u32]) -> NodeGraph {
        let mut nodes = Nodes::default();
        for &[x, y, z] in positions {
            nodes.push(Node::new(x, y, z));
        }
        NodeGraph {
            nodes,
            adjacency: adjacency.to_vec(),
            open: BinaryHeap::default(),
        }
    }

    pub fn closest(&self, first: usize, [x, y, z]: [i32; 3]) -> usize {
        let mut closest_distance = CLOSEST_LIMIT;
        let mut closest = 0;
        for index in first..self.adjacency.len() {
            let node = &self.nodes[index as u32];
            let [dx, dy, dz] = [
                x.wrapping_sub(node.x) as f32,
                y.wrapping_sub(node.y) as f32,
                z.wrapping_sub(node.z) as f32,
            ];
            let distance = dx * dx + dy * dy + dz * dz;
            if distance < closest_distance {
                closest_distance = distance;
                closest = index;
            }
        }
        closest
    }

    pub fn find_path(
        &mut self,
        start: usize,
        end: usize,
        first: usize,
        last: Option<[i32; 3]>,
    ) -> Option<Path> {
        for index in 0..self.adjacency.len() {
            let node = &mut self.nodes[index as u32];
            node.closed = false;
            node.f = 0.0;
            node.g = 0.0;
            node.h = 0.0;
            node.came_from = NO_NODE;
            node.heap_index = -1;
        }
        let (from, to) = (start as u32, end as u32);
        let target = self.nodes[to].position();
        let start_node = &mut self.nodes[from];
        start_node.g = 0.0;
        start_node.h = start_node.distance_to(target);
        start_node.f = start_node.h;
        self.open.clear();
        self.open.insert(&mut self.nodes, from);
        let mut closest = from;
        while !self.open.is_empty() {
            let open = self.open.pop(&mut self.nodes);
            if self.nodes[open].position() == target {
                return Some(self.reconstruct(to, last));
            }
            if self.nodes[open].distance_to(target) < self.nodes[closest].distance_to(target) {
                closest = open;
            }
            self.nodes[open].closed = true;
            let links = self.adjacency[open as usize];
            for index in first..self.adjacency.len() {
                if links & (1 << index) == 0 {
                    continue;
                }
                let next = index as u32;
                if self.nodes[next].closed {
                    continue;
                }
                let tentative =
                    self.nodes[open].g + self.nodes[open].distance_to(self.nodes[next].position());
                if self.nodes[next].in_open_set() && tentative >= self.nodes[next].g {
                    continue;
                }
                let node = &mut self.nodes[next];
                node.came_from = open;
                node.g = tentative;
                node.h = node.distance_to(target);
                let cost = node.g + node.h;
                if node.in_open_set() {
                    self.open.change_cost(&mut self.nodes, next, cost);
                } else {
                    self.nodes[next].f = cost;
                    self.open.insert(&mut self.nodes, next);
                }
            }
        }
        if closest == from {
            return None;
        }
        Some(self.reconstruct(closest, last))
    }

    fn reconstruct(&self, end: u32, last: Option<[i32; 3]>) -> Path {
        let mut nodes = Vec::new();
        let mut current = end;
        loop {
            nodes.push(self.nodes[current]);
            current = self.nodes[current].came_from;
            if current == NO_NODE {
                break;
            }
        }
        nodes.reverse();
        let target = match last {
            Some([x, y, z]) => {
                nodes.push(Node::new(x, y, z));
                [x, y, z]
            }
            None => self.nodes[end].position(),
        };
        Path::new(nodes, target, true)
    }
}
