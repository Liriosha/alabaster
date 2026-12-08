use calcite_nbt::{Compound, Tag};

use crate::layout::{Schema, Shape, Ty};
use crate::read::{option, reads};

pub fn walk(schema: &Schema, root: Ty, data: &mut Tag, target: Ty, f: &mut dyn FnMut(&mut Tag)) {
    let shape = Shape::Ref(root);
    if reads(schema, &shape, data) {
        Walk { schema, target, f }.shape(&shape, data);
    }
}

struct Walk<'a> {
    schema: &'a Schema,
    target: Ty,
    f: &'a mut dyn FnMut(&mut Tag),
}

impl Walk<'_> {
    fn shape(&mut self, shape: &Shape, tag: &mut Tag) {
        match shape {
            Shape::Any | Shape::Str | Shape::Int | Shape::Id => {}
            Shape::Ref(ty) => {
                let schema = self.schema;
                self.shape(schema.ty(*ty), tag);
                if *ty == self.target {
                    (self.f)(tag);
                }
            }
            Shape::List(element) => {
                if let Tag::List(items) = tag {
                    items.iter_mut().for_each(|item| self.shape(element, item));
                }
            }
            Shape::Map(key, value) => {
                if let Tag::Compound(compound) = tag {
                    compound
                        .values_mut()
                        .for_each(|item| self.shape(value, item));
                    if matches!(**key, Shape::Ref(ty) if ty == self.target) {
                        let entries: Vec<(String, Tag)> =
                            std::mem::take(compound).into_iter().collect();
                        *compound = entries
                            .into_iter()
                            .map(|(name, item)| (self.name(name), item))
                            .collect::<Compound>();
                    }
                }
            }
            Shape::Fields(fields) => {
                if let Tag::Compound(compound) = tag {
                    for field in fields {
                        if let Some(value) = compound.get_mut(&field.name)
                            && (field.required || reads(self.schema, &field.shape, value))
                        {
                            self.shape(&field.shape, value);
                        }
                    }
                }
            }
            Shape::Or(first, second) => {
                if reads(self.schema, first, tag) {
                    self.shape(first, tag);
                } else {
                    self.shape(second, tag);
                }
            }
            Shape::And(parts) => parts.iter().for_each(|part| self.shape(part, tag)),
            Shape::Choice(choice) => {
                let schema = self.schema;
                if let Some(option) = option(schema, choice, tag) {
                    self.shape(option, tag);
                }
            }
            Shape::Hook(_, inner) => self.shape(inner, tag),
        }
    }

    fn name(&mut self, name: String) -> String {
        let mut tag = Tag::String(name);
        (self.f)(&mut tag);
        match tag {
            Tag::String(name) => name,
            _ => String::new(),
        }
    }
}
