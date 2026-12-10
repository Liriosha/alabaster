use crate::{IntExpr, ScoreHolder, StoredNumber};
use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Either, Fields, either};
use calcite_java::json::JsonElement;

use super::conditions::entity_target;
use super::holders::{dispatch, identifier, owned_str};
use super::numbers::{Number, defaulted};
use super::references::References;

const SCORE_PROVIDER_TYPES: &str = "minecraft:loot_score_provider_type";

pub fn score<'a>(members: &'a Members, references: &References) -> DataResult<'a, IntExpr> {
    references.reads_score_name();
    let mut fields = Fields::new();
    let holder = fields.take(json::field(members, "target", score_holder));
    let objective = fields.take(json::field(members, "score", json::string));
    let fallback = defaulted(members, "fallback", references, &mut fields);
    fields.finish(|| {
        Some(IntExpr::Score {
            holder: holder?,
            objective: owned_str(objective?),
            fallback: fallback?,
        })
    })
}

fn score_holder(input: &JsonElement) -> DataResult<'_, ScoreHolder> {
    let typed = || {
        dispatch(SCORE_PROVIDER_TYPES, input, |kind, members| match kind {
            "minecraft:fixed" => json::field(members, "name", json::string)
                .map(|name| ScoreHolder::Fixed(owned_str(name))),
            _ => json::field(members, "target", entity_target).map(ScoreHolder::Context),
        })
    };
    either(entity_target(input), typed).map(|found| match found {
        Either::Left(target) => ScoreHolder::Context(target),
        Either::Right(holder) => holder,
    })
}

pub fn storage<'a, T: Number>(
    members: &'a Members,
    references: &References,
) -> DataResult<'a, (StoredNumber, T)> {
    let mut fields = Fields::new();
    let storage = fields.take(json::field(members, "storage", identifier));
    let path = fields.take(json::field(members, "path", |path| {
        nbt_path(path, references)
    }));
    let fallback = defaulted(members, "fallback", references, &mut fields);
    fields.finish(|| {
        Some((
            StoredNumber {
                storage: owned_str(&storage?),
                path: owned_str(path?),
            },
            fallback?,
        ))
    })
}

pub fn nbt_path<'a>(input: &'a JsonElement, references: &References) -> DataResult<'a, &'a str> {
    json::string(input).flat_map(|path| match references.check_path(path) {
        Ok(()) => DataResult::Success(path),
        Err(message) => DataResult::error(move || message),
    })
}
