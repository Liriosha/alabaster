use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Fields};
use calcite_data::{CraftedStack, CraftingRule, entry_id};
use calcite_java::json::JsonElement;

use crate::display::{Display, Slot};
use crate::parts::{
    Source, bounds, ingredient, ingredient_field, sized_list, stack_field, transmute_result,
};
use crate::recipe::{CRAFTING_CATEGORIES, Common, Decoded, Station, common, crafting_category};

const MAX_MATERIAL_COUNT: i32 = 8;

struct Pattern {
    width: usize,
    height: usize,
    slots: Vec<Option<Source>>,
}

fn learnable(rule: CraftingRule, common: Common) -> Decoded {
    let category = crafting_category(common.category);
    Decoded::learnable(Station::Crafting(rule), common, category)
}

fn symbol(input: &JsonElement) -> DataResult<'_, char> {
    json::string(input).flat_map(|symbol| {
        let mut chars = symbol.chars();
        match (chars.next(), chars.next()) {
            (Some(' '), None) => DataResult::fixed("Invalid key entry: ' ' is a reserved symbol."),
            (Some(single), None) if symbol.encode_utf16().count() == 1 => {
                DataResult::Success(single)
            }
            _ => DataResult::error(move || {
                format!(
                    "Invalid key entry: '{symbol}' is an invalid symbol (must be 1 character only)."
                )
            }),
        }
    })
}

fn key(input: &JsonElement) -> DataResult<'_, Vec<(char, Source)>> {
    json::map(input).flat_map(|members| {
        let mut key = Vec::new();
        for (name, value) in members {
            let name_json = JsonElement::String(name.clone());
            let symbol = symbol(&name_json).detach();
            let decoded = ingredient(value);
            match (symbol, decoded) {
                (DataResult::Success(symbol), DataResult::Success(source)) => {
                    key.push((symbol, source))
                }
                (DataResult::Success(symbol), DataResult::Error(message, _)) => {
                    let text = message.render();
                    return DataResult::error(move || format!("Map entry '{symbol}' : {text}"));
                }
                (DataResult::Error(first, _), DataResult::Success(_)) => {
                    return DataResult::Error(first, None);
                }
                (DataResult::Error(first, _), DataResult::Error(second, _)) => {
                    return DataResult::Error(first.append(second), None);
                }
            }
        }
        DataResult::Success(key)
    })
}

fn rows(input: &JsonElement) -> DataResult<'_, Vec<&str>> {
    json::list(input, json::string).flat_map(|rows| {
        if rows.len() > 3 {
            return DataResult::fixed("Invalid pattern: too many rows, 3 is maximum");
        }
        if rows.is_empty() {
            return DataResult::fixed("Invalid pattern: empty pattern not allowed");
        }
        let width = rows[0].encode_utf16().count();
        for row in &rows {
            if row.encode_utf16().count() > 3 {
                return DataResult::fixed("Invalid pattern: too many columns, 3 is maximum");
            }
            if row.encode_utf16().count() != width {
                return DataResult::fixed("Invalid pattern: each row must be the same width");
            }
        }
        DataResult::Success(rows)
    })
}

const SPACE: u16 = b' ' as u16;

fn shrink(pattern: &[&str]) -> Vec<Vec<u16>> {
    let lines: Vec<Vec<u16>> = pattern
        .iter()
        .map(|line| line.encode_utf16().collect())
        .collect();
    let first = |line: &[u16]| line.iter().take_while(|&&unit| unit == SPACE).count();
    let last = |line: &[u16]| {
        line.iter()
            .rposition(|&unit| unit != SPACE)
            .map_or(-1, |index| index as i64)
    };
    let (mut left, mut right, mut top, mut bottom) = (usize::MAX, 0, 0, 0);
    for (index, line) in lines.iter().enumerate() {
        left = left.min(first(line));
        let last_non_space = last(line);
        right = right.max(last_non_space);
        if last_non_space < 0 {
            if top == index {
                top += 1;
            }
            bottom += 1;
        } else {
            bottom = 0;
        }
    }
    if lines.len() == bottom {
        return Vec::new();
    }
    lines[top..lines.len() - bottom]
        .iter()
        .map(|line| line[left..=right as usize].to_vec())
        .collect()
}

fn unpack<'a>(key: Vec<(char, Source)>, rows: &[&str]) -> DataResult<'a, Pattern> {
    let rows = shrink(rows);
    let Some(first) = rows.first() else {
        return crate::throw(
            "java.lang.ArrayIndexOutOfBoundsException: Index 0 out of bounds for length 0"
                .to_owned(),
        );
    };
    let is = |symbol: char, unit: u16| u32::from(symbol) == u32::from(unit);
    let mut unused: Vec<char> = key.iter().map(|(symbol, _)| *symbol).collect();
    let mut slots = Vec::new();
    for &unit in rows.iter().flatten() {
        let slot = if unit == SPACE {
            None
        } else {
            match key.iter().find(|(known, _)| is(*known, unit)) {
                Some((_, source)) => Some(source.clone()),
                None => {
                    let symbol = char::from_u32(u32::from(unit)).unwrap_or('?');
                    return DataResult::error(move || {
                        format!(
                            "Pattern references symbol '{symbol}' but it's not defined in the key"
                        )
                    });
                }
            }
        };
        unused.retain(|known| !is(*known, unit));
        slots.push(slot);
    }
    if !unused.is_empty() {
        let list: Vec<String> = unused.iter().map(char::to_string).collect();
        return DataResult::error(move || {
            format!(
                "Key defines symbols that aren't used in pattern: [{}]",
                list.join(", ")
            )
        });
    }
    DataResult::Success(Pattern {
        width: first.len(),
        height: rows.len(),
        slots,
    })
}

fn pattern<'a>(fields: &mut Fields<'a>, members: &'a Members) -> Option<Pattern> {
    let mut parts = Fields::new();
    let key = parts.take(json::field(members, "key", key));
    let rows = parts.take(json::field(members, "pattern", rows));
    let data = parts.finish(|| Some((key?, rows?)));
    fields.take(data.flat_map(|(key, rows)| unpack(key, &rows)))
}

pub fn shaped(members: &Members) -> DataResult<'_, Decoded> {
    let mut fields = Fields::new();
    let common = common(&mut fields, members, &CRAFTING_CATEGORIES);
    let pattern = pattern(&mut fields, members);
    let result = stack_field(&mut fields, members, "result");
    fields.finish(|| Some(shaped_recipe(pattern?, result?, common?)))
}

fn shaped_recipe(pattern: Pattern, result: CraftedStack, common: Common) -> Decoded {
    let Pattern {
        width,
        height,
        slots,
    } = pattern;
    let ingredients = slots
        .iter()
        .map(|slot| slot.clone().map_or(Slot::Empty, Slot::Tag))
        .collect();
    let rule = CraftingRule::Shaped {
        width,
        height,
        slots: slots
            .iter()
            .map(|slot| slot.as_ref().map(|source| source.items.clone()))
            .collect(),
        result: result.clone(),
    };
    let mut decoded = learnable(rule, common);
    decoded.requirements = slots.into_iter().flatten().collect();
    decoded.displays.push(Display::Shaped {
        width,
        height,
        ingredients,
        result: Slot::Stack(result),
    });
    decoded
}

pub fn shapeless(members: &Members) -> DataResult<'_, Decoded> {
    let mut fields = Fields::new();
    let common = common(&mut fields, members, &CRAFTING_CATEGORIES);
    let result = stack_field(&mut fields, members, "result");
    let ingredients = fields.take(json::field(members, "ingredients", |input| {
        sized_list(input, (1, 9), ingredient)
    }));
    fields.finish(|| {
        let (ingredients, result) = (ingredients?, result?);
        let rule = CraftingRule::Shapeless {
            ingredients: ingredients
                .iter()
                .map(|source| source.items.clone())
                .collect(),
            result: result.clone(),
        };
        let mut decoded = learnable(rule, common?);
        decoded.displays.push(Display::Shapeless {
            ingredients: ingredients.iter().cloned().map(Slot::Tag).collect(),
            result: Slot::Stack(result),
        });
        decoded.requirements = ingredients;
        Some(decoded)
    })
}

pub fn dye(members: &Members) -> DataResult<'_, Decoded> {
    let mut fields = Fields::new();
    let common = common(&mut fields, members, &CRAFTING_CATEGORIES);
    let target = ingredient_field(&mut fields, members, "target");
    let dye = ingredient_field(&mut fields, members, "dye");
    let result = stack_field(&mut fields, members, "result");
    fields.finish(|| {
        let (target, dye, result) = (target?, dye?, result?);
        let component = entry_id("minecraft:data_component_type", "minecraft:dye")
            .expect("dye is a vanilla component");
        let dyes = Slot::OnlyWithComponent(Box::new(Slot::Tag(dye.clone())), component);
        let rule = CraftingRule::Dye {
            target: target.items.clone(),
            dye: dye.items.clone(),
            result,
        };
        let mut decoded = learnable(rule, common?);
        decoded.displays.push(Display::Shapeless {
            ingredients: vec![Slot::Tag(target.clone()), dyes.clone()],
            result: Slot::Dyed(Box::new(dyes), Box::new(Slot::Tag(target.clone()))),
        });
        decoded.requirements = vec![target, dye];
        Some(decoded)
    })
}

pub fn imbue(members: &Members) -> DataResult<'_, Decoded> {
    let mut fields = Fields::new();
    let common = common(&mut fields, members, &CRAFTING_CATEGORIES);
    let source = ingredient_field(&mut fields, members, "source");
    let material = ingredient_field(&mut fields, members, "material");
    let result = stack_field(&mut fields, members, "result");
    fields.finish(|| {
        let (source, material, result) = (source?, material?, result?);
        let mut ingredients = vec![Slot::Tag(material.clone()); 9];
        ingredients[4] = Slot::WithAnyPotion(Box::new(Slot::Tag(source.clone())));
        let display = Display::Shaped {
            width: 3,
            height: 3,
            ingredients,
            result: Slot::WithAnyPotion(Box::new(Slot::Stack(result.clone()))),
        };
        let rule = CraftingRule::Imbue {
            source: source.items.clone(),
            material: material.items.clone(),
            result,
        };
        let mut decoded = learnable(rule, common?);
        decoded.displays.push(display);
        decoded.requirements = vec![material; 9];
        decoded.requirements[4] = source;
        Some(decoded)
    })
}

pub fn transmute(members: &Members) -> DataResult<'_, Decoded> {
    let mut fields = Fields::new();
    let common = common(&mut fields, members, &CRAFTING_CATEGORIES);
    let input = ingredient_field(&mut fields, members, "input");
    let material = ingredient_field(&mut fields, members, "material");
    let counts = fields.take(json::defaulted_field(
        members,
        "material_count",
        || (Some(1), Some(1)),
        |input| bounds(input, (1, MAX_MATERIAL_COUNT)),
    ));
    let result = fields.take(json::field(members, "result", transmute_result));
    let add_count = fields.take(json::defaulted_field(
        members,
        "add_material_count_to_result",
        || false,
        json::boolean,
    ));
    fields.finish(|| {
        let (input, material, (min, max), result, add_count) =
            (input?, material?, counts?, result?, add_count?);
        let (min, max) = (min.unwrap_or(1), max.unwrap_or(MAX_MATERIAL_COUNT));
        let rule = CraftingRule::Transmute {
            input: input.items.clone(),
            material: material.items.clone(),
            min,
            max,
            add_count,
            item: result.item,
            count: result.count,
            patch: result.patch.clone(),
        };
        let mut decoded = learnable(rule, common?);
        let mut ingredients = vec![Slot::Tag(input.clone())];
        for count in min..=max {
            ingredients.push(Slot::Tag(material.clone()));
            let size = if add_count {
                result.count + count
            } else {
                result.count
            };
            let stack = |item: u32| {
                Slot::Stack(CraftedStack {
                    item,
                    count: size,
                    patch: result.patch.clone(),
                })
            };
            let shown = match result.item {
                Some(item) => stack(item),
                None => Slot::Composite(input.items.iter().map(|&item| stack(item)).collect()),
            };
            decoded.displays.push(Display::Shapeless {
                ingredients: ingredients.clone(),
                result: shown,
            });
        }
        decoded.requirements = vec![input];
        decoded
            .requirements
            .extend(std::iter::repeat_n(material, max as usize));
        Some(decoded)
    })
}
