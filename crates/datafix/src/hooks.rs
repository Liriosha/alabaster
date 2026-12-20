use calcite_nbt::Tag;

use crate::id::{by_separator, namespaced, try_parse};
use crate::layout::Hook;
use crate::tables::Lookup;
use crate::tag::{compound, get, get_mut, remove, set, string, text};

static BLOCK_ENTITIES_V99: Lookup = Lookup::new(crate::tables::ITEM_TO_BLOCK_ENTITY_V99);
static BLOCK_ENTITIES_V704: Lookup = Lookup::new(crate::tables::ITEM_TO_BLOCK_ENTITY_V704);
static ENTITIES_V99: Lookup = Lookup::new(crate::tables::ITEM_TO_ENTITY_V99);
static ENTITIES_V705: Lookup = Lookup::new(crate::tables::ITEM_TO_ENTITY_V705);

pub fn read_changes(hook: Hook, tag: &Tag) -> bool {
    match hook {
        Hook::ItemNames99 | Hook::ItemNames704 | Hook::ItemNames705 => {
            get(tag, "tag").is_some_and(|item_tag| {
                get(item_tag, "BlockEntityTag").is_some()
                    || get(item_tag, "EntityTag").is_some_and(|entity| get(entity, "id").is_none())
            })
        }
        Hook::Objective => text(get(tag, "CriteriaName")).is_some(),
        Hook::PlainItemId => matches!(tag, Tag::String(_)),
    }
}

pub fn read(hook: Hook, tag: &mut Tag) {
    match hook {
        Hook::ItemNames99 => add_names(tag, &BLOCK_ENTITIES_V99, &ENTITIES_V99),
        Hook::ItemNames704 => add_names(tag, &BLOCK_ENTITIES_V704, &ENTITIES_V99),
        Hook::ItemNames705 => add_names(tag, &BLOCK_ENTITIES_V704, &ENTITIES_V705),
        Hook::Objective => unpack_objective(tag),
        Hook::PlainItemId => {
            if let Tag::String(_) = tag {
                let id = std::mem::replace(tag, Tag::Byte(0));
                *tag = compound([("id", id), ("count", Tag::Int(1))]);
            }
        }
    }
}

pub fn write(hook: Hook, tag: &mut Tag) {
    if hook == Hook::Objective {
        repack_objective(tag);
    }
}

fn add_names(stack: &mut Tag, block_entities: &Lookup, entities: &Lookup) {
    let item_id = text(get(stack, "id")).map(str::to_owned);
    let Some(item_tag) = get_mut(stack, "tag") else {
        return;
    };
    if let Some(block_entity) = get_mut(item_tag, "BlockEntityTag") {
        let id = item_id
            .as_deref()
            .map_or_else(|| "minecraft:air".to_owned(), namespaced);
        if id != "minecraft:air"
            && let Some(expected) = block_entities.get(&id)
        {
            set(block_entity, "id", string(expected));
        }
    }
    if let Some(entity) = get_mut(item_tag, "EntityTag")
        && get(entity, "id").is_none()
        && let Some(expected) = entities.get(&namespaced(item_id.as_deref().unwrap_or("")))
    {
        set(entity, "id", string(expected));
    }
}

fn unpack_objective(objective: &mut Tag) {
    let Some(name) = text(get(objective, "CriteriaName")).map(str::to_owned) else {
        return;
    };
    let (kind, id) = match name.find(':') {
        None => ("_special".to_owned(), name),
        Some(at) => match (
            by_separator(&name[..at], '.'),
            by_separator(&name[at + 1..], '.'),
        ) {
            (Some((kind_namespace, kind_path)), Some((id_namespace, id_path))) => (
                format!("{kind_namespace}:{kind_path}"),
                format!("{id_namespace}:{id_path}"),
            ),
            _ => ("_special".to_owned(), name),
        },
    };
    set(
        objective,
        "CriteriaType",
        compound([("type", Tag::String(kind)), ("id", Tag::String(id))]),
    );
}

fn repack_objective(objective: &mut Tag) {
    let Some(criteria) = get(objective, "CriteriaType") else {
        return;
    };
    let (Some(kind), Some(id)) = (text(get(criteria, "type")), text(get(criteria, "id"))) else {
        return;
    };
    let name = if kind == "_special" {
        id.to_owned()
    } else {
        format!("{}:{}", pack_with_dot(kind), pack_with_dot(id))
    };
    set(objective, "CriteriaName", Tag::String(name));
    remove(objective, "CriteriaType");
}

fn pack_with_dot(id: &str) -> String {
    match try_parse(id) {
        Some((namespace, path)) => format!("{namespace}.{path}"),
        None => id.to_owned(),
    }
}
