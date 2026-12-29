use std::borrow::Cow;

use calcite_nbt::{Compound, Tag};

use super::CommandError;
use super::collection::{self, actual_index};
use super::{NbtPath, Node, Slot, matches};

impl NbtPath {
    pub fn get<'t>(&self, root: &'t Tag) -> Result<Vec<Cow<'t, Tag>>, CommandError> {
        self.select(root).map_err(|index| self.not_found(index))
    }

    pub fn count_matching(&self, root: &Tag) -> usize {
        self.select(root).map_or(0, |found| found.len())
    }

    pub fn starts_with_child(&self, key: &str) -> bool {
        matches!(self.nodes.first(), Some(Node::Child(name)) if name == key)
    }

    pub fn get_below_root<'t>(
        &self,
        first: Option<&'t Tag>,
    ) -> Result<Vec<Cow<'t, Tag>>, CommandError> {
        self.select_below_root(first)
            .map_err(|index| self.not_found(index))
    }

    pub fn count_matching_below_root(&self, first: Option<&Tag>) -> usize {
        self.select_below_root(first).map_or(0, |found| found.len())
    }

    fn select_below_root<'t>(&self, first: Option<&'t Tag>) -> Result<Vec<Cow<'t, Tag>>, usize> {
        let first = first.ok_or(0usize)?;
        self.select_from(1, vec![Cow::Borrowed(first)])
    }

    fn select<'t>(&self, root: &'t Tag) -> Result<Vec<Cow<'t, Tag>>, usize> {
        self.select_from(0, vec![Cow::Borrowed(root)])
    }

    fn select_from<'t>(
        &self,
        start: usize,
        mut found: Vec<Cow<'t, Tag>>,
    ) -> Result<Vec<Cow<'t, Tag>>, usize> {
        for (index, node) in self.nodes.iter().enumerate().skip(start) {
            let mut next = Vec::new();
            for tag in &found {
                if let Cow::Borrowed(tag) = tag {
                    node.get(tag, &mut next);
                }
            }
            if next.is_empty() {
                return Err(index);
            }
            found = next;
        }
        Ok(found)
    }

    pub(super) fn parents_mut<'t>(&self, root: &'t mut Tag) -> Vec<Slot<'t>> {
        let mut found = vec![Slot::Live(root)];
        for node in &self.nodes[..self.nodes.len().saturating_sub(1)] {
            let mut next = Vec::new();
            for slot in found {
                if let Slot::Live(tag) = slot {
                    node.get_mut(tag, &mut next);
                }
            }
            found = next;
        }
        found
    }

    pub(super) fn get_or_create_parents<'t>(
        &self,
        root: &'t mut Tag,
    ) -> Result<Vec<Slot<'t>>, CommandError> {
        let mut found = vec![Slot::Live(root)];
        for (index, pair) in self.nodes.windows(2).enumerate() {
            let (node, next_node) = (&pair[0], &pair[1]);
            let mut next = Vec::new();
            for slot in found {
                if let Slot::Live(tag) = slot {
                    node.get_or_create(tag, &|| next_node.preferred_parent(), &mut next);
                }
            }
            if next.is_empty() {
                return Err(self.not_found(index));
            }
            found = next;
        }
        Ok(found)
    }

    pub fn get_or_create<'t>(
        &self,
        root: &'t mut Tag,
        value: &dyn Fn() -> Tag,
    ) -> Result<Vec<Slot<'t>>, CommandError> {
        let parents = self.get_or_create_parents(root)?;
        let last = self.last_node()?;
        let mut found = Vec::new();
        for slot in parents {
            if let Slot::Live(tag) = slot {
                last.get_or_create(tag, value, &mut found);
            }
        }
        Ok(found)
    }
}

impl Node {
    fn get<'t>(&self, parent: &'t Tag, out: &mut Vec<Cow<'t, Tag>>) {
        match (self, parent) {
            (Node::AllElements, _) => out.extend(collection::elements(parent)),
            (Node::Child(name), Tag::Compound(compound)) => {
                out.extend(compound.get(name).map(Cow::Borrowed))
            }
            (Node::Index(index), _) => out.extend(
                collection::len(parent)
                    .and_then(|size| actual_index(*index, size))
                    .and_then(|index| collection::element(parent, index)),
            ),
            (Node::MatchElement(pattern), Tag::List(values)) => {
                out.extend(
                    values
                        .iter()
                        .filter(|value| matches(pattern, value))
                        .map(Cow::Borrowed),
                );
            }
            (Node::MatchObject(name, pattern), Tag::Compound(compound)) => {
                out.extend(
                    compound
                        .get(name)
                        .filter(|value| matches(pattern, value))
                        .map(Cow::Borrowed),
                );
            }
            (Node::MatchRoot(pattern), _) if matches(pattern, parent) => {
                out.push(Cow::Borrowed(parent))
            }
            _ => {}
        }
    }

    fn get_mut<'t>(&self, parent: &'t mut Tag, out: &mut Vec<Slot<'t>>) {
        match self {
            Node::AllElements => collection::slots(parent, out),
            Node::Child(name) => {
                if let Tag::Compound(compound) = parent {
                    out.extend(compound.get_mut(name).map(Slot::Live));
                }
            }
            Node::Index(index) => {
                if let Some(index) =
                    collection::len(parent).and_then(|size| actual_index(*index, size))
                {
                    out.extend(collection::slot(parent, index));
                }
            }
            Node::MatchElement(pattern) => {
                if let Tag::List(values) = parent {
                    out.extend(
                        values
                            .iter_mut()
                            .filter(|value| matches(pattern, value))
                            .map(Slot::Live),
                    );
                }
            }
            Node::MatchObject(name, pattern) => {
                if let Tag::Compound(compound) = parent {
                    out.extend(
                        compound
                            .get_mut(name)
                            .filter(|value| matches(pattern, value))
                            .map(Slot::Live),
                    );
                }
            }
            Node::MatchRoot(pattern) => {
                if matches(pattern, parent) {
                    out.push(Slot::Live(parent));
                }
            }
        }
    }

    fn get_or_create<'t>(
        &self,
        parent: &'t mut Tag,
        child: &dyn Fn() -> Tag,
        out: &mut Vec<Slot<'t>>,
    ) {
        match self {
            Node::AllElements => match collection::len(parent) {
                Some(0) => {
                    let value = child();
                    let detached = value.clone();
                    if matches!(collection::add(parent, 0, value), Ok(true)) {
                        out.push(match parent {
                            Tag::List(values) => Slot::Live(&mut values[0]),
                            _ => Slot::Copy(detached),
                        });
                    }
                }
                Some(_) => collection::slots(parent, out),
                None => {}
            },
            Node::Child(name) => {
                if let Tag::Compound(compound) = parent {
                    if compound.get(name).is_none() {
                        compound.insert(name.clone(), child());
                    }
                    out.extend(compound.get_mut(name).map(Slot::Live));
                }
            }
            Node::MatchElement(pattern) => {
                if let Tag::List(values) = parent {
                    if values.iter().any(|value| matches(pattern, value)) {
                        out.extend(
                            values
                                .iter_mut()
                                .filter(|value| matches(pattern, value))
                                .map(Slot::Live),
                        );
                    } else {
                        values.push(Tag::Compound(pattern.copy()));
                        out.extend(values.last_mut().map(Slot::Live));
                    }
                }
            }
            Node::MatchObject(name, pattern) => {
                if let Tag::Compound(compound) = parent {
                    if compound.get(name).is_none() {
                        compound.insert(name.clone(), Tag::Compound(pattern.copy()));
                        out.extend(compound.get_mut(name).map(Slot::Live));
                    } else {
                        out.extend(
                            compound
                                .get_mut(name)
                                .filter(|value| matches(pattern, value))
                                .map(Slot::Live),
                        );
                    }
                }
            }
            Node::Index(_) | Node::MatchRoot(_) => self.get_mut(parent, out),
        }
    }

    pub(super) fn preferred_parent(&self) -> Tag {
        match self {
            Node::AllElements | Node::Index(_) | Node::MatchElement(_) => Tag::List(Vec::new()),
            Node::Child(_) | Node::MatchObject(..) | Node::MatchRoot(_) => {
                Tag::Compound(Compound::new())
            }
        }
    }
}
