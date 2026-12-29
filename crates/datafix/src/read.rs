use calcite_nbt::{Compound, Tag};

use crate::hooks;
use crate::id::namespaced;
use crate::layout::{Choice, Options, Schema, Shape, Ty};
use crate::tag::{get, is_number, text};

pub fn reads(schema: &Schema, shape: &Shape, tag: &Tag) -> bool {
    match shape {
        Shape::Any => true,
        Shape::Str | Shape::Id => matches!(tag, Tag::String(_)),
        Shape::Int => is_number(tag),
        Shape::Ref(ty) => reads(schema, schema.ty(*ty), tag),
        Shape::List(element) => match tag {
            Tag::List(items) => items.iter().all(|item| reads(schema, element, item)),
            Tag::ByteArray(_) | Tag::IntArray(_) | Tag::LongArray(_) => array_items(tag)
                .iter()
                .all(|item| reads(schema, element, item)),
            _ => false,
        },
        Shape::Map(key, value) => match tag {
            Tag::Compound(compound) => compound.iter().all(|(name, item)| {
                reads(schema, key, &Tag::String(name.to_owned())) && reads(schema, value, item)
            }),
            _ => false,
        },
        Shape::Fields(fields) => match tag {
            Tag::Compound(compound) => fields.iter().filter(|field| field.required).all(|field| {
                compound
                    .get(&field.name)
                    .is_some_and(|value| reads(schema, &field.shape, value))
            }),
            _ => fields.iter().all(|field| !field.required),
        },
        Shape::Or(first, second) => reads(schema, first, tag) || reads(schema, second, tag),
        Shape::And(parts) => parts.iter().all(|part| reads(schema, part, tag)),
        Shape::Choice(choice) => {
            option(schema, choice, tag).is_some_and(|option| reads(schema, option, tag))
        }
        Shape::Hook(hook, inner) => {
            if hooks::read_changes(*hook, tag) {
                let mut hooked = tag.clone();
                hooks::read(*hook, &mut hooked);
                reads(schema, inner, &hooked)
            } else {
                reads(schema, inner, tag)
            }
        }
    }
}

pub fn typed(schema: &Schema, ty: Ty, tag: &Tag) -> bool {
    reads(schema, &Shape::Ref(ty), tag)
}

pub fn reread(schema: &Schema, ty: Ty, tag: &mut Tag) {
    let shape = Shape::Ref(ty);
    if reads(schema, &shape, tag) {
        read(schema, &shape, tag);
        crate::raw::remember(schema, ty, tag, true);
    }
}

pub fn option<'s>(schema: &'s Schema, choice: &'s Choice, tag: &Tag) -> Option<&'s Shape> {
    let key = text(get(tag, &choice.key))?;
    let key = if choice.namespaced {
        namespaced(key)
    } else {
        key.to_owned()
    };
    match &choice.options {
        Options::Registry(registry) => schema.option(*registry, &key),
        Options::Listed(listed) => listed
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, shape)| &**shape),
    }
}

pub fn read(schema: &Schema, shape: &Shape, tag: &mut Tag) {
    match shape {
        Shape::Any | Shape::Str | Shape::Int => {}
        Shape::Id => {
            if let Tag::String(id) = tag {
                *id = namespaced(id);
            }
        }
        Shape::Ref(ty) => read(schema, schema.ty(*ty), tag),
        Shape::List(element) => {
            if !matches!(tag, Tag::List(_)) {
                *tag = Tag::List(array_items(tag));
            }
            if let Tag::List(items) = tag {
                items
                    .iter_mut()
                    .for_each(|item| read(schema, element, item));
            }
        }
        Shape::Map(key, value) => {
            if let Tag::Compound(compound) = tag {
                if names_change(key) {
                    let entries: Vec<(String, Tag)> =
                        std::mem::take(compound).into_iter().collect();
                    *compound = entries
                        .into_iter()
                        .map(|(name, item)| (read_name(schema, key, name), item))
                        .collect::<Compound>();
                }
                compound
                    .values_mut()
                    .for_each(|item| read(schema, value, item));
            }
        }
        Shape::Fields(fields) => {
            if let Tag::Compound(compound) = tag {
                for field in fields {
                    if let Some(value) = compound.get_mut(&field.name)
                        && reads(schema, &field.shape, value)
                    {
                        read(schema, &field.shape, value);
                    }
                }
            }
        }
        Shape::Or(first, second) => {
            if reads(schema, first, tag) {
                read(schema, first, tag);
            } else {
                read(schema, second, tag);
            }
        }
        Shape::And(parts) => parts.iter().for_each(|part| read(schema, part, tag)),
        Shape::Choice(choice) => {
            if choice.namespaced
                && let Tag::Compound(compound) = tag
                && let Some(Tag::String(key)) = compound.get_mut(&choice.key)
            {
                *key = namespaced(key);
            }
            if let Some(option) = option(schema, choice, tag) {
                read(schema, option, tag);
            }
        }
        Shape::Hook(hook, inner) => {
            hooks::read(*hook, tag);
            read(schema, inner, tag);
        }
    }
}

pub fn write(schema: &Schema, shape: &Shape, tag: &mut Tag) {
    match shape {
        Shape::Any | Shape::Str | Shape::Int | Shape::Id => {}
        Shape::Ref(ty) => write(schema, schema.ty(*ty), tag),
        Shape::List(element) => {
            if let Tag::List(items) = tag {
                items
                    .iter_mut()
                    .for_each(|item| write(schema, element, item));
            }
        }
        Shape::Map(_, value) => {
            if let Tag::Compound(compound) = tag {
                compound
                    .values_mut()
                    .for_each(|item| write(schema, value, item));
            }
        }
        Shape::Fields(fields) => {
            if let Tag::Compound(compound) = tag {
                for field in fields {
                    if let Some(value) = compound.get_mut(&field.name)
                        && reads(schema, &field.shape, value)
                    {
                        write(schema, &field.shape, value);
                    }
                }
            }
        }
        Shape::Or(first, second) => {
            if reads(schema, first, tag) {
                write(schema, first, tag);
            } else {
                write(schema, second, tag);
            }
        }
        Shape::And(parts) => parts.iter().for_each(|part| write(schema, part, tag)),
        Shape::Choice(choice) => {
            if let Some(option) = option(schema, choice, tag) {
                write(schema, option, tag);
            }
        }
        Shape::Hook(hook, inner) => {
            write(schema, inner, tag);
            hooks::write(*hook, tag);
        }
    }
}

fn names_change(key: &Shape) -> bool {
    !matches!(key, Shape::Any | Shape::Str)
}

fn read_name(schema: &Schema, key: &Shape, name: String) -> String {
    let mut tag = Tag::String(name);
    read(schema, key, &mut tag);
    match tag {
        Tag::String(name) => name,
        _ => unreachable!("a map key reads as a string"),
    }
}

pub fn array_items(tag: &Tag) -> Vec<Tag> {
    match tag {
        Tag::ByteArray(values) => values.iter().map(|&value| Tag::Byte(value)).collect(),
        Tag::IntArray(values) => values.iter().map(|&value| Tag::Int(value)).collect(),
        Tag::LongArray(values) => values.iter().map(|&value| Tag::Long(value)).collect(),
        _ => Vec::new(),
    }
}
