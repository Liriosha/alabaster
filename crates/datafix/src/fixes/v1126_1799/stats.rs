use calcite_nbt::{Compound, Tag};

use super::block_states::upgrade_name;
use super::flatten_item;
use crate::fix::Cx;
use crate::id::try_parse;
use crate::layout::Ty;
use crate::read::reread;
use crate::tables::{
    SPECIAL_OBJECTIVE_CRITERIA, STATS_CUSTOM, STATS_ENTITIES, STATS_ENTITY_KEYS, STATS_ITEM_KEYS,
    STATS_SKIP,
};
use crate::tag::{get, get_mut, is_number, string, text};

fn lookup(table: &'static [(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(from, _)| *from == key)
        .map(|(_, to)| *to)
}

fn unpack_legacy_key(key: &str) -> Option<(String, String)> {
    if STATS_SKIP.contains(&key) {
        return None;
    }
    if let Some(custom) = lookup(STATS_CUSTOM, key) {
        return Some(("minecraft:custom".to_owned(), custom.to_owned()));
    }
    let split = key.match_indices('.').nth(1)?.0;
    let prefix = &key[..split];
    let rest = key[split + 1..].replace('.', ":");
    if prefix == "stat.mineBlock" {
        return Some(("minecraft:mined".to_owned(), upgrade_name(&rest)));
    }
    if let Some(kind) = lookup(STATS_ITEM_KEYS, prefix) {
        let item = flatten_item(&rest, 0).map_or(rest, str::to_owned);
        return Some((kind.to_owned(), item));
    }
    let kind = lookup(STATS_ENTITY_KEYS, prefix)?;
    let entity = lookup(STATS_ENTITIES, &rest).map_or(rest, str::to_owned);
    Some((kind.to_owned(), entity))
}

pub fn pack_with_dot(id: &str) -> String {
    match try_parse(id) {
        Some((namespace, path)) => format!("{namespace}.{path}"),
        None => id.to_owned(),
    }
}

pub fn stats_counter(cx: &mut Cx) {
    let output = cx.output();
    cx.each(Ty::Stats, |stats| {
        let mut grouped: Vec<(String, Compound)> = Vec::new();
        if let Tag::Compound(entries) = &*stats {
            for (key, value) in entries.iter().filter(|(_, value)| is_number(value)) {
                let Some((kind, id)) = unpack_legacy_key(key) else {
                    continue;
                };
                match grouped.iter_mut().find(|(group, _)| *group == kind) {
                    Some((_, group)) => {
                        group.insert(id, value.clone());
                    }
                    None => grouped.push((kind, [(id, value.clone())].into_iter().collect())),
                }
            }
        }
        let groups: Compound = grouped
            .into_iter()
            .map(|(kind, group)| (kind, Tag::Compound(group)))
            .collect();
        *stats = Tag::Compound(
            [("stats".to_owned(), Tag::Compound(groups))]
                .into_iter()
                .collect(),
        );
        reread(output, Ty::Stats, stats);
    });
    cx.each(Ty::Objective, |objective| {
        if let Some(Tag::String(name)) = get_mut(objective, "CriteriaName")
            && !SPECIAL_OBJECTIVE_CRITERIA.contains(&name.as_str())
        {
            *name = match unpack_legacy_key(name) {
                None => "dummy".to_owned(),
                Some((kind, id)) => format!("{}:{}", pack_with_dot(&kind), pack_with_dot(&id)),
            };
        }
        reread(output, Ty::Objective, objective);
    });
}

pub fn rename_custom_stats(cx: &mut Cx, renames: &'static [(&'static str, &'static str)]) {
    let rename = |id: &str| lookup(renames, id).map_or_else(|| id.to_owned(), str::to_owned);
    cx.each(Ty::Stats, |stats| {
        if let Some(Tag::Compound(custom)) =
            get_mut(stats, "stats").and_then(|stats| get_mut(stats, "minecraft:custom"))
        {
            let old = std::mem::take(custom);
            *custom = old
                .into_iter()
                .map(|(id, value)| (rename(&id), value))
                .collect();
        }
    });
    cx.each(Ty::Objective, |objective| {
        if let Some(criteria) = get_mut(objective, "CriteriaType")
            && text(get(criteria, "type")) == Some("minecraft:custom")
            && let Some(Tag::String(id)) = get_mut(criteria, "id")
        {
            *id = rename(id);
        }
    });
}

pub fn display_names_to_components(cx: &mut Cx, ty: Ty) {
    cx.each(ty, |holder| {
        if let Some(Tag::String(name)) = get_mut(holder, "DisplayName") {
            *name = super::text_json(name);
        }
    });
}

pub fn objective_render_types(cx: &mut Cx) {
    cx.each(Ty::Objective, |objective| {
        if text(get(objective, "RenderType")).is_none() {
            let render = if text(get(objective, "CriteriaName")) == Some("health") {
                "hearts"
            } else {
                "integer"
            };
            crate::tag::set(objective, "RenderType", string(render));
        }
    });
}
