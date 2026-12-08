use super::{NIL, PosSet};

impl PosSet {
    fn balance_deletion(&mut self, mut root: u32, mut x: u32) -> u32 {
        loop {
            if x == NIL || x == root {
                return root;
            }
            let mut xp = self.parent_of(x);
            if xp == NIL {
                self.paint(x, false);
                return x;
            }
            if self.is_red(x) {
                self.paint(x, false);
                return root;
            }
            let left_side = self.left_of(xp) == x;
            let sibling_of = |set: &PosSet, parent: u32| {
                if left_side {
                    set.right_of(parent)
                } else {
                    set.left_of(parent)
                }
            };
            let mut sibling = sibling_of(self, xp);
            if self.is_red(sibling) {
                self.paint(sibling, false);
                self.paint(xp, true);
                root = if left_side {
                    self.rotate_left(root, xp)
                } else {
                    self.rotate_right(root, xp)
                };
                xp = self.parent_of(x);
                sibling = sibling_of(self, xp);
            }
            if sibling == NIL {
                x = xp;
                continue;
            }
            let (near, far) = if left_side {
                (self.left_of(sibling), self.right_of(sibling))
            } else {
                (self.right_of(sibling), self.left_of(sibling))
            };
            if !self.is_red(far) && !self.is_red(near) {
                self.paint(sibling, true);
                x = xp;
                continue;
            }
            if !self.is_red(far) {
                self.paint(near, false);
                self.paint(sibling, true);
                root = if left_side {
                    self.rotate_right(root, sibling)
                } else {
                    self.rotate_left(root, sibling)
                };
                xp = self.parent_of(x);
                sibling = sibling_of(self, xp);
            }
            if sibling != NIL {
                let red = xp != NIL && self.is_red(xp);
                self.paint(sibling, red);
                let far = if left_side {
                    self.right_of(sibling)
                } else {
                    self.left_of(sibling)
                };
                self.paint(far, false);
            }
            if xp != NIL {
                self.paint(xp, false);
                root = if left_side {
                    self.rotate_left(root, xp)
                } else {
                    self.rotate_right(root, xp)
                };
            }
            x = root;
        }
    }

    pub(super) fn remove_tree_node(&mut self, bucket: usize, node: u32) {
        let mut first = self.table[bucket];
        let mut root = first;
        let (succ, pred) = (
            self.nodes[node as usize].next,
            self.nodes[node as usize].prev,
        );
        if pred == NIL {
            first = succ;
            self.table[bucket] = succ;
        } else {
            self.nodes[pred as usize].next = succ;
        }
        if succ != NIL {
            self.nodes[succ as usize].prev = pred;
        }
        if first == NIL {
            return;
        }
        if self.nodes[root as usize].parent != NIL {
            root = self.root(root);
        }
        let (left, right) = (
            self.nodes[node as usize].left,
            self.nodes[node as usize].right,
        );
        let replacement = if left != NIL && right != NIL {
            let mut successor = right;
            while self.nodes[successor as usize].left != NIL {
                successor = self.nodes[successor as usize].left;
            }
            let color = self.nodes[successor as usize].red;
            self.nodes[successor as usize].red = self.nodes[node as usize].red;
            self.nodes[node as usize].red = color;
            let successor_right = self.nodes[successor as usize].right;
            let parent = self.nodes[node as usize].parent;
            if successor == right {
                self.nodes[node as usize].parent = successor;
                self.nodes[successor as usize].right = node;
            } else {
                let successor_parent = self.nodes[successor as usize].parent;
                self.nodes[node as usize].parent = successor_parent;
                if successor_parent != NIL {
                    if successor == self.nodes[successor_parent as usize].left {
                        self.nodes[successor_parent as usize].left = node;
                    } else {
                        self.nodes[successor_parent as usize].right = node;
                    }
                }
                self.nodes[successor as usize].right = right;
                self.nodes[right as usize].parent = successor;
            }
            self.nodes[node as usize].left = NIL;
            self.nodes[node as usize].right = successor_right;
            if successor_right != NIL {
                self.nodes[successor_right as usize].parent = node;
            }
            self.nodes[successor as usize].left = left;
            self.nodes[left as usize].parent = successor;
            self.nodes[successor as usize].parent = parent;
            if parent == NIL {
                root = successor;
            } else if node == self.nodes[parent as usize].left {
                self.nodes[parent as usize].left = successor;
            } else {
                self.nodes[parent as usize].right = successor;
            }
            if successor_right != NIL {
                successor_right
            } else {
                node
            }
        } else if left != NIL {
            left
        } else if right != NIL {
            right
        } else {
            node
        };
        if replacement != node {
            let parent = self.nodes[node as usize].parent;
            self.nodes[replacement as usize].parent = parent;
            if parent == NIL {
                root = replacement;
                self.nodes[replacement as usize].red = false;
            } else if node == self.nodes[parent as usize].left {
                self.nodes[parent as usize].left = replacement;
            } else {
                self.nodes[parent as usize].right = replacement;
            }
            let entry = &mut self.nodes[node as usize];
            entry.left = NIL;
            entry.right = NIL;
            entry.parent = NIL;
        }
        if !self.nodes[node as usize].red {
            self.balance_deletion(root, replacement);
        }
        if replacement == node {
            let parent = self.nodes[node as usize].parent;
            self.nodes[node as usize].parent = NIL;
            if parent != NIL {
                if node == self.nodes[parent as usize].left {
                    self.nodes[parent as usize].left = NIL;
                } else if node == self.nodes[parent as usize].right {
                    self.nodes[parent as usize].right = NIL;
                }
            }
        }
    }
}
