use std::borrow::Cow;

use calcite_nbt::Tag;

use super::collection::{self, OutOfBounds, actual_index};
use super::{CommandError, NbtPath, Node, Slot, failure, matches, string};

const EXPECTED_LIST: &str = "commands.data.modify.expected_list";
const INVALID_INDEX: &str = "commands.data.modify.invalid_index";

impl NbtPath {
    pub fn set(&self, root: &mut Tag, value: Cow<'_, Tag>) -> Result<i32, CommandError> {
        self.check_depth(&value)?;
        let parents = self.get_or_create_parents(root)?;
        let last = self.last_node()?;
        let mut value = Some(value);
        let mut parents = parents.into_iter().peekable();
        let mut changed = 0;
        while let Some(slot) = parents.next() {
            let Slot::Live(parent) = slot else { continue };
            let current = match parents.peek() {
                None => value.take().expect("only the last parent takes the value"),
                Some(_) => Cow::Borrowed(
                    value
                        .as_deref()
                        .expect("only the last parent takes the value"),
                ),
            };
            changed += last.set_tag(parent, current);
        }
        Ok(changed)
    }

    pub fn insert(
        &self,
        index: i32,
        root: &mut Tag,
        values: &[Cow<'_, Tag>],
    ) -> Result<i32, CommandError> {
        for value in values {
            self.check_depth(value)?;
        }
        let targets = self.get_or_create(root, &|| Tag::List(Vec::new()))?;
        let mut modified = 0;
        for target in targets {
            let list = match target {
                Slot::Live(list) if collection::len(list).is_some() => list,
                other => return Err(expected_list(other.tag())),
            };
            let size = collection::len(list).unwrap_or(0) as i64;
            let mut position = if index < 0 {
                size + i64::from(index) + 1
            } else {
                i64::from(index)
            };
            let mut changed = false;
            for value in values {
                match collection::add(list, position, value.clone().into_owned()) {
                    Ok(true) => {
                        position += 1;
                        changed = true;
                    }
                    Ok(false) => {}
                    Err(OutOfBounds) => {
                        return Err(failure(INVALID_INDEX, vec![Tag::Int(position as i32)]));
                    }
                }
            }
            if changed {
                modified += 1;
            }
        }
        Ok(modified)
    }

    pub fn remove(&self, root: &mut Tag) -> Result<i32, CommandError> {
        let last = self.last_node()?;
        Ok(self
            .parents_mut(root)
            .into_iter()
            .map(|slot| match slot {
                Slot::Live(parent) => last.remove_tag(parent),
                Slot::Copy(_) => 0,
            })
            .sum())
    }
}

fn expected_list(tag: &Tag) -> CommandError {
    failure(EXPECTED_LIST, vec![string(&tag.to_string())])
}

impl Node {
    fn set_tag(&self, parent: &mut Tag, value: Cow<'_, Tag>) -> i32 {
        match self {
            Node::AllElements => set_all(parent, &value),
            Node::Child(name) => match parent {
                Tag::Compound(compound) => match compound.get_mut(name) {
                    Some(previous) if *previous == *value => 0,
                    Some(previous) => {
                        *previous = value.into_owned();
                        1
                    }
                    None => {
                        compound.insert(name.clone(), value.into_owned());
                        1
                    }
                },
                _ => 0,
            },
            Node::Index(index) => {
                let Some(index) =
                    collection::len(parent).and_then(|size| actual_index(*index, size))
                else {
                    return 0;
                };
                let unchanged =
                    collection::element(parent, index).is_some_and(|previous| *previous == *value);
                i32::from(!unchanged && collection::set(parent, index, value.into_owned()))
            }
            Node::MatchElement(pattern) => match parent {
                Tag::List(values) if values.is_empty() => {
                    values.push(value.into_owned());
                    1
                }
                Tag::List(values) => {
                    let mut changed = 0;
                    for element in values.iter_mut() {
                        if matches(pattern, element) && *element != *value {
                            *element = value.clone().into_owned();
                            changed += 1;
                        }
                    }
                    changed
                }
                _ => 0,
            },
            Node::MatchObject(name, pattern) => match parent {
                Tag::Compound(compound) => match compound.get(name) {
                    Some(current) if matches(pattern, current) && *current != *value => {
                        compound.insert(name.clone(), value.into_owned());
                        1
                    }
                    _ => 0,
                },
                _ => 0,
            },
            Node::MatchRoot(_) => 0,
        }
    }

    fn remove_tag(&self, parent: &mut Tag) -> i32 {
        match self {
            Node::AllElements => match collection::len(parent) {
                Some(size) if size > 0 => {
                    collection::clear(parent);
                    size as i32
                }
                _ => 0,
            },
            Node::Child(name) => match parent {
                Tag::Compound(compound) => i32::from(compound.remove(name).is_some()),
                _ => 0,
            },
            Node::Index(index) => {
                match collection::len(parent).and_then(|size| actual_index(*index, size)) {
                    Some(index) => {
                        collection::remove(parent, index);
                        1
                    }
                    None => 0,
                }
            }
            Node::MatchElement(pattern) => match parent {
                Tag::List(values) => {
                    let before = values.len();
                    values.retain(|value| !matches(pattern, value));
                    (before - values.len()) as i32
                }
                _ => 0,
            },
            Node::MatchObject(name, pattern) => match parent {
                Tag::Compound(compound)
                    if compound
                        .get(name)
                        .is_some_and(|value| matches(pattern, value)) =>
                {
                    compound.remove(name);
                    1
                }
                _ => 0,
            },
            Node::MatchRoot(_) => 0,
        }
    }
}

fn set_all(parent: &mut Tag, value: &Tag) -> i32 {
    let Some(size) = collection::len(parent) else {
        return 0;
    };
    if size == 0 {
        let _ = collection::add(parent, 0, value.clone());
        return 1;
    }
    let unchanged = collection::elements(parent)
        .iter()
        .filter(|element| ***element == *value)
        .count();
    let changed = size - unchanged;
    if changed == 0 {
        return 0;
    }
    collection::clear(parent);
    if !matches!(collection::add(parent, 0, value.clone()), Ok(true)) {
        return 0;
    }
    for index in 1..size {
        let _ = collection::add(parent, index as i64, value.clone());
    }
    changed as i32
}
