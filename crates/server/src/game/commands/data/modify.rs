use std::borrow::Cow;

use calcite_nbt::{Compound, Tag};

use super::super::arguments::{integer, nbt, nbt_path};
use super::super::compute::{compute_paths, computed_tag};
use super::super::message::{CommandError, failure, string};
use super::super::nbt_path::{NbtPath, Slot, check_depth};
use super::super::{Ctx, Executor};
use super::TARGET;
use crate::game::Game;

const TARGET_PATH: &str = "targetPath";
const SOURCE: &str = "source";
const SOURCE_PATH: &str = "sourcePath";
const VALUE: &str = "value";
const PROVIDER: &str = "provider";
const INDEX: &str = "index";
const START: &str = "start";
const END: &str = "end";
const EXPECTED_OBJECT: &str = "commands.data.modify.expected_object";
const EXPECTED_VALUE: &str = "commands.data.modify.expected_value";
const INVALID_SUBSTRING: &str = "commands.data.modify.invalid_substring";
const INSERT: u8 = 0;
const PREPEND: u8 = 1;
const APPEND: u8 = 2;
const SET: u8 = 3;
const MERGE: u8 = 4;

pub fn executors(holders: &[&str]) -> Vec<(String, Executor)> {
    let modifications: [(&str, Executor, Executor); 5] = [
        (
            "insert index",
            modify::<INSERT, false>,
            modify::<INSERT, true>,
        ),
        ("prepend", modify::<PREPEND, false>, modify::<PREPEND, true>),
        ("append", modify::<APPEND, false>, modify::<APPEND, true>),
        ("set", modify::<SET, false>, modify::<SET, true>),
        ("merge", modify::<MERGE, false>, modify::<MERGE, true>),
    ];
    let mut list = Vec::new();
    for target in holders {
        for (modification, from, stringify) in modifications {
            let base = format!("data modify {target} target targetPath {modification}");
            for source in holders {
                list.push((format!("{base} from {source} source"), from));
                list.push((format!("{base} from {source} source sourcePath"), from));
                list.push((format!("{base} string {source} source"), stringify));
                list.push((
                    format!("{base} string {source} source sourcePath"),
                    stringify,
                ));
                list.push((
                    format!("{base} string {source} source sourcePath start"),
                    stringify,
                ));
                list.push((
                    format!("{base} string {source} source sourcePath start end"),
                    stringify,
                ));
            }
            list.push((format!("{base} value value"), from));
            list.extend(
                compute_paths()
                    .into_iter()
                    .map(|path| (format!("{base} {path}"), from)),
            );
        }
    }
    list
}

fn modify<const KIND: u8, const STRINGIFY: bool>(
    game: &mut Game,
    context: &Ctx,
) -> Result<i32, CommandError> {
    let mut sources = sources(game, context, STRINGIFY)?;
    let target = game.accessor(context, TARGET)?;
    let path = nbt_path(context, TARGET_PATH);
    let (result, message) = game.change_data(
        &target,
        (Some(path), game.shows_success(&context.source, true)),
        KIND == SET && path.children_only(),
        |data| match KIND {
            INSERT => path.insert(integer(context, INDEX), data, &sources),
            PREPEND => path.insert(0, data, &sources),
            APPEND => path.insert(-1, data, &sources),
            SET => path.set(data, sources.pop().expect("sources are never empty")),
            _ => merge(path, data, &sources),
        },
    )?;
    game.send_success(&context.source, || message, true);
    Ok(result)
}

fn sources<'c>(
    game: &mut Game,
    context: &'c Ctx,
    stringify: bool,
) -> Result<Vec<Cow<'c, Tag>>, CommandError> {
    if context.argument(VALUE).is_some() {
        return Ok(vec![Cow::Borrowed(nbt(context, VALUE))]);
    }
    if context.argument(PROVIDER).is_some() {
        return Ok(vec![Cow::Owned(computed_tag(game, context)?)]);
    }
    let accessor = game.accessor(context, SOURCE)?;
    game.load_data(&accessor);
    let found: Vec<Cow<'c, Tag>> = match context.argument(SOURCE_PATH) {
        Some(_) => {
            let path = nbt_path(context, SOURCE_PATH);
            game.read_path(&accessor, path, |found| {
                Ok(found
                    .into_iter()
                    .map(|tag| Cow::Owned(tag.into_owned()))
                    .collect())
            })?
        }
        None => vec![Cow::Owned(game.read_data(&accessor, Tag::clone))],
    };
    if !stringify {
        return Ok(found);
    }
    let start = context.argument(START).map(|_| integer(context, START));
    let end = context.argument(END).map(|_| integer(context, END));
    found
        .iter()
        .map(|tag| {
            Ok(Cow::Owned(Tag::String(substring(
                &as_text(tag)?,
                start,
                end,
            )?)))
        })
        .collect()
}

fn as_text(tag: &Tag) -> Result<String, CommandError> {
    match tag {
        Tag::String(text) => Ok(text.clone()),
        Tag::Byte(_)
        | Tag::Short(_)
        | Tag::Int(_)
        | Tag::Long(_)
        | Tag::Float(_)
        | Tag::Double(_) => Ok(tag.to_string()),
        other => Err(failure(EXPECTED_VALUE, vec![string(&other.to_string())])),
    }
}

fn substring(text: &str, start: Option<i32>, end: Option<i32>) -> Result<String, CommandError> {
    let Some(start) = start else {
        return Ok(text.to_owned());
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    let length = units.len() as i32;
    let start = offset(start, length);
    let end = end.map_or(length, |end| offset(end, length));
    if start < 0 || end > length || start > end {
        return Err(failure(
            INVALID_SUBSTRING,
            vec![Tag::Int(start), Tag::Int(end)],
        ));
    }
    Ok(String::from_utf16_lossy(
        &units[start as usize..end as usize],
    ))
}

fn offset(index: i32, length: i32) -> i32 {
    if index >= 0 { index } else { length + index }
}

fn merge(path: &NbtPath, data: &mut Tag, sources: &[Cow<'_, Tag>]) -> Result<i32, CommandError> {
    let mut combined = Compound::new();
    for source in sources {
        check_depth(source, 0)?;
        let Tag::Compound(source) = &**source else {
            return Err(expected_object(source));
        };
        combined.merge(source);
    }
    let mut changed = 0;
    for target in path.get_or_create(data, &|| Tag::Compound(Compound::new()))? {
        let target = match target {
            Slot::Live(Tag::Compound(target)) => target,
            other => return Err(expected_object(other.tag())),
        };
        let original = target.copy();
        target.merge(&combined);
        if *target != original {
            changed += 1;
        }
    }
    Ok(changed)
}

fn expected_object(tag: &Tag) -> CommandError {
    failure(EXPECTED_OBJECT, vec![string(&tag.to_string())])
}
