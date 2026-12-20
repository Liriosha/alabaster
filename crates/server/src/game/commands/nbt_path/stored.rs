use std::borrow::Cow;

use calcite_brigadier::StringReader;
use calcite_loot::{CopyOperation, MergeStrategy};
use calcite_nbt::{Compound, Tag};

use super::super::exception_text;
use super::{NbtPath, Slot};

pub(crate) fn check_loot_path(text: &str) -> Result<(), String> {
    match NbtPath::parse(&mut StringReader::new(text)) {
        Ok(_) => Ok(()),
        Err(error) => Err(format!(
            "Failed to parse path {text}: {}",
            exception_text(&error)
        )),
    }
}

pub(crate) fn stored_number(root: &Tag, path: &str) -> Option<Tag> {
    let path = NbtPath::parse(&mut StringReader::new(path)).ok()?;
    match path.get(root).ok()?.as_slice() {
        [single] if single.double_value().is_some() => Some(single.clone().into_owned()),
        _ => None,
    }
}

pub(crate) fn copy_custom_data(
    operations: &[CopyOperation],
    source: &Tag,
    current: Option<&Compound>,
) -> Option<Compound> {
    let mut target: Option<Tag> = None;
    for operation in operations {
        let (Ok(from), Ok(to)) = (parsed(&operation.source), parsed(&operation.target)) else {
            continue;
        };
        let Ok(found) = from.get(source) else {
            continue;
        };
        if found.is_empty() {
            continue;
        }
        let root = target.get_or_insert_with(|| {
            Tag::Compound(current.map_or_else(Compound::new, Compound::copy))
        });
        let sources: Vec<Tag> = found.into_iter().map(|tag| tag.into_owned()).collect();
        merge(operation.strategy, root, &to, &sources);
    }
    match target {
        Some(Tag::Compound(compound)) => Some(compound),
        _ => None,
    }
}

fn parsed(path: &str) -> Result<NbtPath, ()> {
    NbtPath::parse(&mut StringReader::new(path)).map_err(|_| ())
}

fn merge(strategy: MergeStrategy, root: &mut Tag, path: &NbtPath, sources: &[Tag]) {
    match strategy {
        MergeStrategy::Replace => {
            if let Some(last) = sources.last() {
                let _ = path.set(root, Cow::Borrowed(last));
            }
        }
        MergeStrategy::Append => {
            for slot in path
                .get_or_create(root, &|| Tag::List(Vec::new()))
                .unwrap_or_default()
            {
                if let Slot::Live(Tag::List(list)) = slot {
                    list.extend(sources.iter().cloned());
                }
            }
        }
        MergeStrategy::Merge => {
            for slot in path
                .get_or_create(root, &|| Tag::Compound(Compound::new()))
                .unwrap_or_default()
            {
                if let Slot::Live(Tag::Compound(compound)) = slot {
                    for source in sources {
                        if let Tag::Compound(source) = source {
                            compound.merge(source);
                        }
                    }
                }
            }
        }
    }
}
