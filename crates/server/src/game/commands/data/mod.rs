mod accessor;
mod modify;

pub use accessor::Accessor;

use std::borrow::Cow;

use calcite_brigadier::Suggestions;
use calcite_java::character::utf16_len;
use calcite_java::mth::floor;
use calcite_nbt::Tag;

use super::super::Game;
use super::arguments::{double, nbt, nbt_path};
use super::message::{CommandError, Message, failure, string};
use super::nbt_path::check_depth;
use super::suggestions::{Builder, Suggester, suggest_resources};
use super::{Ctx, Executor};

const TARGET: &str = "target";
const NBT: &str = "nbt";
const PATH: &str = "path";
const SCALE: &str = "scale";
const PORTED_HOLDERS: [&str; 3] = ["block", "entity", "storage"];
const HOLDERS: [&str; 3] = ["block target", "entity target", "storage target"];
const MODIFICATIONS: [&str; 5] = ["append", "insert index", "merge", "prepend", "set"];
const SOURCES: [&str; 2] = ["from", "string"];
const STORAGE_NODES: [&str; 9] = [
    "data get storage target",
    "data merge storage target",
    "data modify storage target",
    "data remove storage target",
    "execute if data storage source",
    "execute store result storage target",
    "execute store success storage target",
    "execute unless data storage source",
    "function name with storage source",
];

pub fn executors() -> Vec<(String, Executor)> {
    let mut list: Vec<(String, Executor)> = Vec::new();
    for holder in PORTED_HOLDERS {
        list.push((format!("data get {holder} target"), get_all));
        list.push((format!("data get {holder} target path"), get_path));
        list.push((format!("data get {holder} target path scale"), get_scaled));
        list.push((format!("data merge {holder} target nbt"), merge));
        list.push((format!("data remove {holder} target path"), remove));
    }
    list.extend(modify::executors(&PORTED_HOLDERS));
    list
}

pub fn suggesters() -> Vec<(String, Suggester)> {
    let mut list: Vec<(String, Suggester)> = STORAGE_NODES
        .iter()
        .map(|path| ((*path).to_owned(), suggest_storage as Suggester))
        .collect();
    for holder in HOLDERS {
        for modification in MODIFICATIONS {
            for source in SOURCES {
                let path = format!(
                    "data modify {holder} targetPath {modification} {source} storage source"
                );
                list.push((path, suggest_storage));
            }
        }
    }
    list
}

fn suggest_storage(game: &Game, _: &Ctx, mut builder: Builder) -> Suggestions<Message> {
    let keys: Vec<String> = game.shared.world.loot.storage.lock().keys().collect();
    suggest_resources(keys.iter().map(String::as_str), &mut builder, "");
    builder.build()
}

fn get_all(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let accessor = game.accessor(context, TARGET)?;
    game.load_data(&accessor);
    let data = game.data(&accessor);
    game.send_success(
        &context.source,
        || game.query_message(&accessor, &data),
        false,
    );
    Ok(1)
}

fn get_path(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let accessor = game.accessor(context, TARGET)?;
    let path = nbt_path(context, PATH);
    game.load_data(&accessor);
    let tag = game.read_path(&accessor, path, |found| only(found).map(Cow::into_owned))?;
    let result = match &tag {
        Tag::Compound(compound) => compound.len() as i32,
        Tag::String(text) => utf16_len(text) as i32,
        Tag::List(values) => values.len() as i32,
        Tag::ByteArray(values) => values.len() as i32,
        Tag::IntArray(values) => values.len() as i32,
        Tag::LongArray(values) => values.len() as i32,
        number => floor(
            number
                .double_value()
                .expect("the remaining tags are numbers"),
        ),
    };
    game.send_success(
        &context.source,
        || game.query_message(&accessor, &tag),
        false,
    );
    Ok(result)
}

fn get_scaled(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let accessor = game.accessor(context, TARGET)?;
    let path = nbt_path(context, PATH);
    let scale = double(context, SCALE);
    game.load_data(&accessor);
    let Some(number) = game.read_path(&accessor, path, |found| {
        only(found).map(|tag| tag.double_value())
    })?
    else {
        return Err(failure(
            "commands.data.get.invalid",
            vec![string(path.as_str())],
        ));
    };
    let result = floor(number * scale);
    game.send_success(
        &context.source,
        || game.scaled_message(&accessor, path, scale, result),
        false,
    );
    Ok(result)
}

pub(super) fn only(found: Vec<Cow<'_, Tag>>) -> Result<Cow<'_, Tag>, CommandError> {
    let mut found = found.into_iter();
    let first = found.next().expect("a path finds something or fails");
    if found.next().is_some() {
        return Err(failure("commands.data.get.multiple", Vec::new()));
    }
    Ok(first)
}

fn merge(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let accessor = game.accessor(context, TARGET)?;
    let argument = nbt(context, NBT);
    let Tag::Compound(addition) = argument else {
        unreachable!("compound arguments hold compounds")
    };
    let (_, message) = game.change_data(
        &accessor,
        (None, game.shows_success(&context.source, true)),
        false,
        |data| {
            check_depth(argument, 0)?;
            let Tag::Compound(old) = data else {
                unreachable!("data holders hold compounds")
            };
            let mut result = old.copy();
            result.merge(addition);
            if result == *old {
                return Ok(0);
            }
            *data = Tag::Compound(result);
            Ok(1)
        },
    )?;
    game.send_success(&context.source, || message, true);
    Ok(1)
}

fn remove(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let accessor = game.accessor(context, TARGET)?;
    let path = nbt_path(context, PATH);
    let (count, message) = game.change_data(
        &accessor,
        (Some(path), game.shows_success(&context.source, true)),
        true,
        |data| path.remove(data),
    )?;
    game.send_success(&context.source, || message, true);
    Ok(count)
}
