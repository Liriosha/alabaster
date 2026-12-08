struct Position {
    node: usize,
    parent: Option<usize>,
    previous: Option<usize>,
    child_index: i32,
    children: Vec<usize>,
    ancestor: usize,
    thread: Option<usize>,
    x: i32,
    y: f32,
    modifier: f32,
    change: f32,
    shift: f32,
}

struct Layout<'a> {
    positions: Vec<Position>,
    children: &'a [Vec<usize>],
    has_display: &'a [bool],
}

pub fn run(
    root: usize,
    children: &[Vec<usize>],
    has_display: &[bool],
    locations: &mut [(f32, f32)],
) {
    let mut layout = Layout {
        positions: Vec::new(),
        children,
        has_display,
    };
    let top = layout.create(root, None, None, 1, 0);
    layout.first_walk(top);
    let start = layout.positions[top].y;
    let min = layout.second_walk(top, 0.0, 0, start);
    if min < 0.0 {
        layout.third_walk(top, -min);
    }
    for position in &layout.positions {
        locations[position.node] = (position.x as f32, position.y);
    }
}

impl Layout<'_> {
    fn create(
        &mut self,
        node: usize,
        parent: Option<usize>,
        previous: Option<usize>,
        child_index: i32,
        depth: i32,
    ) -> usize {
        let index = self.positions.len();
        self.positions.push(Position {
            node,
            parent,
            previous,
            child_index,
            children: Vec::new(),
            ancestor: index,
            thread: None,
            x: depth,
            y: -1.0,
            modifier: 0.0,
            change: 0.0,
            shift: 0.0,
        });
        let mut last = None;
        for &child in &self.children[node] {
            last = self.add_child(index, child, last);
        }
        index
    }

    fn add_child(&mut self, this: usize, node: usize, previous: Option<usize>) -> Option<usize> {
        if self.has_display[node] {
            let index = self.positions[this].children.len() as i32 + 1;
            let depth = self.positions[this].x + 1;
            let created = self.create(node, Some(this), previous, index, depth);
            self.positions[this].children.push(created);
            Some(created)
        } else {
            let mut previous = previous;
            for &grandchild in &self.children[node] {
                previous = self.add_child(this, grandchild, previous);
            }
            previous
        }
    }

    fn first_walk(&mut self, this: usize) {
        let children = self.positions[this].children.clone();
        let previous = self.positions[this].previous;
        if children.is_empty() {
            self.positions[this].y =
                previous.map_or(0.0, |previous| self.positions[previous].y + 1.0);
            return;
        }
        let mut default_ancestor = None;
        for &child in &children {
            self.first_walk(child);
            default_ancestor = Some(self.apportion(child, default_ancestor.unwrap_or(child)));
        }
        self.execute_shifts(this);
        let first = self.positions[children[0]].y;
        let last = self.positions[children[children.len() - 1]].y;
        let midpoint = (first + last) / 2.0;
        match previous {
            Some(previous) => {
                let y = self.positions[previous].y + 1.0;
                self.positions[this].y = y;
                self.positions[this].modifier = y - midpoint;
            }
            None => self.positions[this].y = midpoint,
        }
    }

    fn second_walk(&mut self, this: usize, modifier_sum: f32, depth: i32, min: f32) -> f32 {
        let position = &mut self.positions[this];
        position.y += modifier_sum;
        position.x = depth;
        let mut min = min;
        if position.y < min {
            min = position.y;
        }
        let modifier = position.modifier;
        for child in self.positions[this].children.clone() {
            min = self.second_walk(child, modifier_sum + modifier, depth + 1, min);
        }
        min
    }

    fn third_walk(&mut self, this: usize, offset: f32) {
        self.positions[this].y += offset;
        for child in self.positions[this].children.clone() {
            self.third_walk(child, offset);
        }
    }

    fn execute_shifts(&mut self, this: usize) {
        let mut shift = 0.0f32;
        let mut change = 0.0f32;
        for child in self.positions[this].children.clone().into_iter().rev() {
            let child = &mut self.positions[child];
            child.y += shift;
            child.modifier += shift;
            change += child.change;
            shift += child.shift + change;
        }
    }

    fn previous_or_thread(&self, this: usize) -> Option<usize> {
        let position = &self.positions[this];
        position
            .thread
            .or_else(|| position.children.first().copied())
    }

    fn next_or_thread(&self, this: usize) -> Option<usize> {
        let position = &self.positions[this];
        position
            .thread
            .or_else(|| position.children.last().copied())
    }

    fn apportion(&mut self, this: usize, default_ancestor: usize) -> usize {
        let Some(previous) = self.positions[this].previous else {
            return default_ancestor;
        };
        let parent = self.positions[this].parent.expect("a sibling has a parent");
        let mut vir = this;
        let mut vor = this;
        let mut vil = previous;
        let mut vol = self.positions[parent].children[0];
        let mut sir = self.positions[this].modifier;
        let mut sor = sir;
        let mut sil = self.positions[vil].modifier;
        let mut sol = self.positions[vol].modifier;
        while let (Some(next_vil), Some(previous_vir)) =
            (self.next_or_thread(vil), self.previous_or_thread(vir))
        {
            vil = next_vil;
            vir = previous_vir;
            vol = self
                .previous_or_thread(vol)
                .expect("the left contour is as deep");
            vor = self
                .next_or_thread(vor)
                .expect("the right contour is as deep");
            self.positions[vor].ancestor = this;
            let shift = self.positions[vil].y + sil - (self.positions[vir].y + sir) + 1.0;
            if shift > 0.0 {
                let ancestor = self.get_ancestor(vil, this, default_ancestor);
                self.move_subtree(ancestor, this, shift);
                sir += shift;
                sor += shift;
            }
            sil += self.positions[vil].modifier;
            sir += self.positions[vir].modifier;
            sol += self.positions[vol].modifier;
            sor += self.positions[vor].modifier;
        }
        if let Some(next) = self.next_or_thread(vil)
            && self.next_or_thread(vor).is_none()
        {
            self.positions[vor].thread = Some(next);
            self.positions[vor].modifier += sil - sor;
            return default_ancestor;
        }
        if let Some(previous) = self.previous_or_thread(vir)
            && self.previous_or_thread(vol).is_none()
        {
            self.positions[vol].thread = Some(previous);
            self.positions[vol].modifier += sir - sol;
        }
        this
    }

    fn move_subtree(&mut self, this: usize, right: usize, shift: f32) {
        let subtrees =
            (self.positions[right].child_index - self.positions[this].child_index) as f32;
        if subtrees != 0.0 {
            self.positions[right].change -= shift / subtrees;
            self.positions[this].change += shift / subtrees;
        }
        let right = &mut self.positions[right];
        right.shift += shift;
        right.y += shift;
        right.modifier += shift;
    }

    fn get_ancestor(&self, this: usize, other: usize, default_ancestor: usize) -> usize {
        let ancestor = self.positions[this].ancestor;
        let parent = self.positions[other]
            .parent
            .expect("a sibling has a parent");
        if self.positions[parent].children.contains(&ancestor) {
            ancestor
        } else {
            default_ancestor
        }
    }
}
