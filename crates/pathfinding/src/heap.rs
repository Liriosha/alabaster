use std::cmp::Ordering;

use crate::node::Nodes;

#[derive(Default)]
pub struct BinaryHeap {
    heap: Vec<u32>,
}

impl BinaryHeap {
    pub fn clear(&mut self) {
        self.heap.clear();
    }

    pub fn heap(&self) -> &[u32] {
        &self.heap
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    pub fn insert(&mut self, nodes: &mut Nodes, id: u32) {
        assert!(nodes[id].heap_index < 0, "a node joins the open set twice");
        self.heap.push(id);
        let index = self.heap.len() - 1;
        nodes[id].heap_index = index as i32;
        self.up_heap(nodes, index);
    }

    pub fn pop(&mut self, nodes: &mut Nodes) -> u32 {
        let popped = self.heap.swap_remove(0);
        if !self.heap.is_empty() {
            self.down_heap(nodes, 0);
        }
        nodes[popped].heap_index = -1;
        popped
    }

    pub fn change_cost(&mut self, nodes: &mut Nodes, id: u32, cost: f32) {
        let old = nodes[id].f;
        nodes[id].f = cost;
        let index = nodes[id].heap_index as usize;
        if cost < old {
            self.up_heap(nodes, index);
        } else {
            self.down_heap(nodes, index);
        }
    }

    fn up_heap(&mut self, nodes: &mut Nodes, mut index: usize) {
        let id = self.heap[index];
        let cost = nodes[id].f;
        while index > 0 {
            let parent_index = (index - 1) >> 1;
            let parent = self.heap[parent_index];
            if !less(cost, nodes[parent].f) {
                break;
            }
            self.heap[index] = parent;
            nodes[parent].heap_index = index as i32;
            index = parent_index;
        }
        self.heap[index] = id;
        nodes[id].heap_index = index as i32;
    }

    fn down_heap(&mut self, nodes: &mut Nodes, mut index: usize) {
        let id = self.heap[index];
        let cost = nodes[id].f;
        let size = self.heap.len();
        loop {
            let left_index = 1 + (index << 1);
            let right_index = left_index + 1;
            if left_index >= size {
                break;
            }
            let left = self.heap[left_index];
            let left_cost = nodes[left].f;
            let (right, right_cost) = if right_index >= size {
                (None, f32::INFINITY)
            } else {
                let right = self.heap[right_index];
                (Some(right), nodes[right].f)
            };
            if left_cost < right_cost {
                if !less(left_cost, cost) {
                    break;
                }
                self.heap[index] = left;
                nodes[left].heap_index = index as i32;
                index = left_index;
            } else {
                if !less(right_cost, cost) {
                    break;
                }
                let right =
                    right.expect("a right child costs less than infinity only when it exists");
                self.heap[index] = right;
                nodes[right].heap_index = index as i32;
                index = right_index;
            }
        }
        self.heap[index] = id;
        nodes[id].heap_index = index as i32;
    }
}

fn less(first: f32, second: f32) -> bool {
    first.partial_cmp(&second) == Some(Ordering::Less)
}
