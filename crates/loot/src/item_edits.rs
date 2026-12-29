use crate::{
    AttributeEdit, BookCover, CustomModelEdit, ExplosionEdit, ItemEdit, ListEdit, ListOperation,
};
use calcite_data::{dye_diffuse_color, registry};
use calcite_items::{
    ItemStack, Stored, Value, component_id, decode_component, encode_component, mix_dyes,
};
use calcite_nbt::{Compound, Tag};

use crate::context::LootContext;
use crate::functions::with_potion;
use crate::numbers::{float, int};
use crate::random::LootRandom;

const TOOLTIP_DISPLAY: &str = "minecraft:tooltip_display";
const CUSTOM_MODEL_DATA: &str = "minecraft:custom_model_data";
const DYED_COLOR: &str = "minecraft:dyed_color";
const BANNER_PATTERNS: &str = "minecraft:banner_patterns";
const FIREWORKS: &str = "minecraft:fireworks";
const FIREWORK_EXPLOSION: &str = "minecraft:firework_explosion";
const WRITTEN_BOOK: &str = "minecraft:written_book_content";
const WRITABLE_BOOK: &str = "minecraft:writable_book_content";
const CONTAINER_LOOT: &str = "minecraft:container_loot";
const ATTRIBUTE_MODIFIERS: &str = "minecraft:attribute_modifiers";
const LORE: &str = "minecraft:lore";
const MAX_LORE: usize = 256;
const POTIONS: &str = "minecraft:potion";
const DYE_COLORS: i32 = 16;
const MAX_PAGES: usize = 100;

pub fn apply_edit<R: LootRandom>(
    edit: &ItemEdit,
    mut stack: ItemStack,
    context: &mut LootContext<'_, R>,
) -> ItemStack {
    match edit {
        ItemEdit::ToggleTooltips(toggles) => {
            edit_component(&mut stack, TOOLTIP_DISPLAY, Compound::new, |display| {
                toggle(display, toggles)
            })
        }
        ItemEdit::CustomModelData(model) => {
            edit_component(&mut stack, CUSTOM_MODEL_DATA, Compound::new, |data| {
                apply_model(data, model, context)
            })
        }
        ItemEdit::RandomDyes(count) => return random_dyes(stack, int(count, context), context),
        ItemEdit::RandomPotion(options) => {
            if let Some(potion) = random_potion(options.as_deref(), context) {
                stack = with_potion(stack, potion);
            }
        }
        ItemEdit::BannerPatterns { patterns, append } => {
            edit_list(&mut stack, BANNER_PATTERNS, |layers| {
                if !append {
                    layers.clear();
                }
                layers.extend(list_of(patterns).iter().cloned());
            })
        }
        ItemEdit::Fireworks {
            explosions,
            flight_duration,
        } => {
            edit_component(&mut stack, FIREWORKS, Compound::new, |fireworks| {
                apply_fireworks(fireworks, explosions.as_ref(), *flight_duration, context)
            });
        }
        ItemEdit::FireworkExplosion(explosion) => {
            edit_component(&mut stack, FIREWORK_EXPLOSION, small_ball, |current| {
                apply_explosion(current, explosion)
            })
        }
        ItemEdit::BookCover(cover) => {
            edit_component(&mut stack, WRITTEN_BOOK, empty_book, |book| {
                apply_cover(book, cover)
            })
        }
        ItemEdit::WritablePages(pages) => {
            edit_component(&mut stack, WRITABLE_BOOK, Compound::new, |book| {
                edit_field_list(book, "pages", pages, MAX_PAGES, context)
            });
        }
        ItemEdit::WrittenPages(pages) => {
            edit_component(&mut stack, WRITTEN_BOOK, empty_book, |book| {
                edit_field_list(book, "pages", pages, usize::MAX, context);
                book.remove("resolved");
            })
        }
        ItemEdit::Lore { lines, text, .. } => {
            let original = current_list(&stack, LORE);
            let resolved = crate::texts::resolved(text.as_deref(), context);
            let values = resolved.as_deref().unwrap_or(&lines.values);
            let edited = apply_operation(lines.operation, &original, values, MAX_LORE, context);
            set_from_tag(&mut stack, LORE, Tag::List(edited));
        }
        ItemEdit::Attributes { modifiers, replace } => {
            let mut entries = if *replace {
                Vec::new()
            } else {
                current_list(&stack, ATTRIBUTE_MODIFIERS)
            };
            add_modifiers(&mut entries, modifiers, context);
            set_from_tag(&mut stack, ATTRIBUTE_MODIFIERS, Tag::List(entries));
        }
        ItemEdit::ContainerLootTable { table, seed } => {
            if !stack.is_empty() {
                let mut loot = Compound::new();
                loot.insert("loot_table".to_owned(), Tag::String(table.to_string()));
                loot.insert("seed".to_owned(), Tag::Long(*seed));
                set_from_tag(&mut stack, CONTAINER_LOOT, Tag::Compound(loot));
            }
        }
    }
    stack
}

fn set_from_tag(stack: &mut ItemStack, name: &str, tag: Tag) {
    let id = component_id(name).expect("vanilla registers every edited component");
    if let Ok(value) = decode_component(&Stored, id, &tag).into_result() {
        stack.set_component(name, value);
    }
}

fn current_tag(stack: &ItemStack, name: &str) -> Option<Tag> {
    let id = component_id(name).expect("vanilla registers every edited component");
    stack
        .component(name)
        .map(|value| encode_component(id, value))
}

fn edit_component(
    stack: &mut ItemStack,
    name: &str,
    default: fn() -> Compound,
    change: impl FnOnce(&mut Compound),
) {
    let mut compound = match current_tag(stack, name) {
        Some(Tag::Compound(compound)) => compound,
        _ => default(),
    };
    change(&mut compound);
    set_from_tag(stack, name, Tag::Compound(compound));
}

fn current_list(stack: &ItemStack, name: &str) -> Vec<Tag> {
    match current_tag(stack, name) {
        Some(Tag::List(list)) => list,
        _ => Vec::new(),
    }
}

fn edit_list(stack: &mut ItemStack, name: &str, change: impl FnOnce(&mut Vec<Tag>)) {
    let mut list = current_list(stack, name);
    change(&mut list);
    set_from_tag(stack, name, Tag::List(list));
}

fn list_of(tag: &Tag) -> &[Tag] {
    match tag {
        Tag::List(list) => list,
        _ => std::slice::from_ref(tag),
    }
}

fn small_ball() -> Compound {
    let mut compound = Compound::new();
    compound.insert("shape".to_owned(), Tag::String("small_ball".to_owned()));
    compound
}

fn empty_book() -> Compound {
    let mut compound = Compound::new();
    compound.insert("title".to_owned(), Tag::String(String::new()));
    compound.insert("author".to_owned(), Tag::String(String::new()));
    compound.insert("resolved".to_owned(), Tag::Byte(1));
    compound
}

pub fn apply_operation<T: Clone, R: LootRandom>(
    operation: ListOperation,
    original: &[T],
    replacement: &[T],
    max: usize,
    context: &mut LootContext<'_, R>,
) -> Vec<T> {
    let (result, error) = match operation {
        ListOperation::ReplaceAll => (Some(replacement.to_vec()), ""),
        ListOperation::Append if original.len() + replacement.len() > max => {
            (None, "Contents overflow in section append")
        }
        ListOperation::Append => (Some([original, replacement].concat()), ""),
        ListOperation::Insert { offset } if offset > original.len() => {
            (None, "Cannot insert when offset is out of bounds")
        }
        ListOperation::Insert { .. } if original.len() + replacement.len() > max => {
            (None, "Contents overflow in section insertion")
        }
        ListOperation::Insert { offset } => (
            Some([&original[..offset], replacement, &original[offset..]].concat()),
            "",
        ),
        ListOperation::ReplaceSection { offset, .. } if offset > original.len() => {
            (None, "Cannot replace when offset is out of bounds")
        }
        ListOperation::ReplaceSection { offset, size } => {
            let resume = offset + size.unwrap_or(replacement.len());
            let tail = if resume < original.len() {
                &original[resume..]
            } else {
                &[]
            };
            let result = [&original[..offset], replacement, tail].concat();
            if result.len() > max {
                (None, "Contents overflow in section replacement")
            } else {
                (Some(result), "")
            }
        }
    };
    result.unwrap_or_else(|| {
        context.params.level.log_error(error);
        original.to_vec()
    })
}

fn edit_field_list<R: LootRandom>(
    compound: &mut Compound,
    field: &str,
    edit: &ListEdit<Tag>,
    max: usize,
    context: &mut LootContext<'_, R>,
) {
    let original = match compound.get(field) {
        Some(Tag::List(list)) => list.clone(),
        _ => Vec::new(),
    };
    let edited = apply_operation(edit.operation, &original, &edit.values, max, context);
    compound.insert(field.to_owned(), Tag::List(edited));
}

fn toggle(display: &mut Compound, toggles: &[(Box<str>, bool)]) {
    let mut hidden: Vec<Tag> = match display.get("hidden_components") {
        Some(Tag::List(list)) => list.clone(),
        _ => Vec::new(),
    };
    for (component, shown) in toggles {
        let name = Tag::String(component.to_string());
        let position = hidden.iter().position(|entry| *entry == name);
        match (position, *shown) {
            (Some(index), true) => {
                hidden.remove(index);
            }
            (None, false) => hidden.push(name),
            _ => {}
        }
    }
    display.insert("hidden_components".to_owned(), Tag::List(hidden));
}

fn apply_model<R: LootRandom>(
    data: &mut Compound,
    model: &CustomModelEdit,
    context: &mut LootContext<'_, R>,
) {
    let floats = model.floats.as_ref().map(|edit| {
        (
            edit.operation,
            edit.values
                .iter()
                .map(|value| Tag::Float(float(value, context)))
                .collect::<Vec<_>>(),
        )
    });
    let flags = model.flags.as_ref().map(|edit| {
        (
            edit.operation,
            edit.values
                .iter()
                .map(|flag| Tag::Byte(i8::from(*flag)))
                .collect(),
        )
    });
    let strings = model.strings.as_ref().map(|edit| {
        (
            edit.operation,
            edit.values
                .iter()
                .map(|text| Tag::String(text.to_string()))
                .collect(),
        )
    });
    let colors = model.colors.as_ref().map(|edit| {
        (
            edit.operation,
            edit.values
                .iter()
                .map(|value| Tag::Int(int(value, context)))
                .collect(),
        )
    });
    for (field, part) in [
        ("floats", floats),
        ("flags", flags),
        ("strings", strings),
        ("colors", colors),
    ] {
        if let Some((operation, values)) = part {
            let edit = ListEdit {
                values: values.into_boxed_slice(),
                operation,
            };
            edit_field_list(data, field, &edit, usize::MAX, context);
        }
    }
}

fn random_dyes<R: LootRandom>(
    stack: ItemStack,
    rolls: i32,
    context: &mut LootContext<'_, R>,
) -> ItemStack {
    if rolls <= 0 {
        return stack;
    }
    let colors: Vec<i32> = (0..rolls)
        .map(|_| dye_diffuse_color(context.random.next_int_bounded(DYE_COLORS) as usize))
        .collect();
    let current = match stack.component(DYED_COLOR) {
        Some(Value::Int(rgb)) => Some(*rgb),
        _ => None,
    };
    let mut result = stack.copy_with_count(1);
    result.set_component(DYED_COLOR, Value::Int(mix_dyes(current, &colors)));
    result
}

fn random_potion<R: LootRandom>(
    options: Option<&[u32]>,
    context: &mut LootContext<'_, R>,
) -> Option<u32> {
    let all: Vec<u32>;
    let choices = match options {
        Some(options) => options,
        None => {
            all =
                (0..registry(POTIONS).map_or(0, |potions| potions.entries.len()) as u32).collect();
            &all
        }
    };
    (!choices.is_empty())
        .then(|| choices[context.random.next_int_bounded(choices.len() as i32) as usize])
}

fn apply_fireworks<R: LootRandom>(
    fireworks: &mut Compound,
    explosions: Option<&ListEdit<Tag>>,
    flight_duration: Option<i32>,
    context: &mut LootContext<'_, R>,
) {
    if let Some(duration) = flight_duration {
        fireworks.insert("flight_duration".to_owned(), Tag::Byte(duration as i8));
    }
    if let Some(edit) = explosions {
        edit_field_list(fireworks, "explosions", edit, usize::MAX, context);
    }
}

fn apply_explosion(current: &mut Compound, explosion: &ExplosionEdit) {
    let replaced = [
        ("shape", &explosion.shape),
        ("colors", &explosion.colors),
        ("fade_colors", &explosion.fade_colors),
    ];
    for (field, value) in replaced {
        if let Some(value) = value {
            current.insert(field.to_owned(), value.clone());
        }
    }
    for (field, flag) in [
        ("has_trail", explosion.trail),
        ("has_twinkle", explosion.twinkle),
    ] {
        if let Some(flag) = flag {
            current.insert(field.to_owned(), Tag::Byte(i8::from(flag)));
        }
    }
}

fn apply_cover(book: &mut Compound, cover: &BookCover) {
    if let Some(title) = &cover.title {
        book.insert("title".to_owned(), title.clone());
    }
    if let Some(author) = &cover.author {
        book.insert("author".to_owned(), Tag::String(author.to_string()));
    }
    if let Some(generation) = cover.generation {
        book.insert("generation".to_owned(), Tag::Int(generation));
    }
}

fn add_modifiers<R: LootRandom>(
    entries: &mut Vec<Tag>,
    modifiers: &[AttributeEdit],
    context: &mut LootContext<'_, R>,
) {
    for modifier in modifiers {
        let slot =
            modifier.slots[context.random.next_int_bounded(modifier.slots.len() as i32) as usize];
        let amount = float(&modifier.amount, context);
        let same = |entry: &Tag| match entry {
            Tag::Compound(entry) => {
                entry.get("type") == Some(&Tag::String(modifier.attribute.to_string()))
                    && entry.get("id") == Some(&Tag::String(modifier.id.to_string()))
            }
            _ => false,
        };
        entries.retain(|entry| !same(entry));
        let mut entry = Compound::new();
        entry.insert(
            "type".to_owned(),
            Tag::String(modifier.attribute.to_string()),
        );
        entry.insert("id".to_owned(), Tag::String(modifier.id.to_string()));
        entry.insert("amount".to_owned(), Tag::Double(f64::from(amount)));
        entry.insert(
            "operation".to_owned(),
            Tag::String(modifier.operation.to_owned()),
        );
        entry.insert("slot".to_owned(), Tag::String(slot.to_owned()));
        entries.push(Tag::Compound(entry));
    }
}
