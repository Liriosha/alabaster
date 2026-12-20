use crate::{
    ContainerKind, ContextSource, CopyOperation, EntityTarget, LootEntry, LootFunction, NbtSource,
};
use calcite_data::registry;
use calcite_items::{ItemStack, Patch, Value};
use calcite_nbt::Tag;

use crate::chest_functions::{custom_data, store_custom_data};
use crate::context::{EntityFacts, LootContext};
use crate::functions::apply;
use crate::random::LootRandom;
use crate::table::contents;

const CUSTOM_NAME: &str = "minecraft:custom_name";
const PROFILE: &str = "minecraft:profile";
const PLAYER_HEAD: &str = "minecraft:player_head";
const COMPONENT_TYPES: &str = "minecraft:data_component_type";

fn entity<'a, R: LootRandom>(
    context: &LootContext<'a, R>,
    target: EntityTarget,
) -> Option<&'a EntityFacts> {
    context
        .params
        .entity
        .and_then(|entity| entity.target(target))
}

fn set_or_remove(stack: &mut ItemStack, name: &str, value: Option<&Value>) {
    match value {
        Some(value) => stack.set_component(name, value.clone()),
        None => stack.remove_component(name),
    }
}

pub fn copy_name<R: LootRandom>(
    mut stack: ItemStack,
    source: ContextSource,
    context: &LootContext<'_, R>,
) -> ItemStack {
    let name = match source {
        ContextSource::Entity(target) => {
            entity(context, target).map(|facts| facts.custom_name.as_ref())
        }
        ContextSource::BlockEntity => context
            .params
            .block_entity
            .and_then(|block_entity| block_entity.name.as_ref())
            .map(Option::as_ref),
        ContextSource::Tool => None,
    };
    if let Some(name) = name {
        set_or_remove(&mut stack, CUSTOM_NAME, name);
    }
    stack
}

fn nbt_source<R: LootRandom>(source: &NbtSource, context: &LootContext<'_, R>) -> Option<Tag> {
    match source {
        NbtSource::Storage(id) => Some(context.params.level.storage(id)),
        NbtSource::Context(ContextSource::Entity(target)) => entity(context, *target)
            .and_then(|facts| facts.saved.clone())
            .map(Tag::Compound),
        NbtSource::Context(ContextSource::BlockEntity) => context
            .params
            .block_entity
            .and_then(|block_entity| block_entity.saved.clone())
            .map(Tag::Compound),
        NbtSource::Context(ContextSource::Tool) => None,
    }
}

pub fn copy_custom_data<R: LootRandom>(
    stack: ItemStack,
    source: &NbtSource,
    operations: &[CopyOperation],
    context: &LootContext<'_, R>,
) -> ItemStack {
    let Some(tag) = nbt_source(source, context) else {
        return stack;
    };
    match context
        .params
        .level
        .copy_custom_data(operations, &tag, custom_data(&stack))
    {
        Some(data) => store_custom_data(stack, data),
        None => stack,
    }
}

pub fn fill_player_head<R: LootRandom>(
    mut stack: ItemStack,
    target: EntityTarget,
    context: &LootContext<'_, R>,
) -> ItemStack {
    let player_head = registry("minecraft:item")
        .and_then(|items| items.id_of(PLAYER_HEAD))
        .map(|id| id as u32);
    if Some(stack.item) == player_head
        && let Some(profile) = entity(context, target).and_then(|facts| facts.profile.as_ref())
    {
        stack.set_component(PROFILE, profile.clone());
    }
    stack
}

fn wanted(id: u16, include: Option<&[u16]>, exclude: Option<&[u16]>) -> bool {
    !exclude.is_some_and(|exclude| exclude.contains(&id))
        && include.is_none_or(|include| include.contains(&id))
}

fn copy_each<'v>(
    stack: &mut ItemStack,
    (include, exclude): (Option<&[u16]>, Option<&[u16]>),
    value: impl Fn(u16) -> Option<&'v Value>,
) {
    let count = registry(COMPONENT_TYPES).map_or(0, |types| types.entries.len()) as u16;
    let all: Vec<u16> = (0..count).collect();
    for id in include.unwrap_or(&all) {
        if wanted(*id, None, exclude)
            && let Some(value) = value(*id)
        {
            stack.apply_components(&Patch(vec![(*id, Some(value.clone()))]));
        }
    }
}

pub fn copy_components<R: LootRandom>(
    mut stack: ItemStack,
    source: ContextSource,
    (include, exclude): (Option<&[u16]>, Option<&[u16]>),
    context: &LootContext<'_, R>,
) -> ItemStack {
    match source {
        ContextSource::BlockEntity => {
            if let Some(block_entity) = context.params.block_entity {
                let copied = block_entity
                    .components
                    .iter()
                    .filter(|(id, _)| wanted(*id, include, exclude))
                    .map(|(id, value)| (*id, Some(value.clone())))
                    .collect();
                stack.apply_components(&Patch(copied));
            }
        }
        ContextSource::Tool => {
            if let Some(tool) = context.params.tool.filter(|tool| !tool.is_empty()) {
                copy_each(&mut stack, (include, exclude), |id| {
                    tool.component_by_id(id)
                });
            }
        }
        ContextSource::Entity(target) => {
            if let Some(facts) = entity(context, target) {
                copy_each(&mut stack, (include, exclude), |id| facts.component(id));
            }
        }
    }
    stack
}

pub fn set_contents<R: LootRandom>(
    mut stack: ItemStack,
    kind: ContainerKind,
    entries: &[LootEntry],
    context: &mut LootContext<'_, R>,
) -> ItemStack {
    if stack.is_empty() {
        return stack;
    }
    let items = contents(entries, context);
    if let Err(thrown) = stack.set_container_items(kind, items) {
        context.thrown.get_or_insert_with(|| thrown.to_owned());
    }
    stack
}

pub fn modify_contents<R: LootRandom>(
    mut stack: ItemStack,
    kind: ContainerKind,
    modifier: &LootFunction,
    context: &mut LootContext<'_, R>,
) -> ItemStack {
    if stack.is_empty() {
        return stack;
    }
    let Some(items) = stack.container_items(kind) else {
        return stack;
    };
    let modified = items
        .into_iter()
        .map(|item| {
            if item.is_empty() {
                return item;
            }
            let mut item = apply(modifier, item, context);
            item.count = item.count.min(item.max_stack_size());
            item
        })
        .collect();
    if let Err(thrown) = stack.set_container_items(kind, modified) {
        context.thrown.get_or_insert_with(|| thrown.to_owned());
    }
    stack
}
