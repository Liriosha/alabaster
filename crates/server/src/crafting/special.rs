use calcite_data::{CraftedStack, Ingredient, banner_color, crafting_remainder, firework_color};
use calcite_items::{ItemStack, Patch, Value, component_id};

use super::assemble::{applied, created, with_original};
use super::{DYE, Grid, test};

const FIREWORK_EXPLOSION: &str = "minecraft:firework_explosion";
const FIREWORKS: &str = "minecraft:fireworks";
const WRITTEN_BOOK_CONTENT: &str = "minecraft:written_book_content";
const BANNER_PATTERNS: &str = "minecraft:banner_patterns";
const BASE_COLOR: &str = "minecraft:base_color";
const SMALL_BALL: u16 = 0;
const WHITE: u16 = 0;
const GENERATION: usize = 2;
const MAX_FUEL: i32 = 3;
const MAX_COPIED_PATTERNS: usize = 6;

fn dye_of(stack: &ItemStack) -> usize {
    match stack.component(DYE) {
        Some(Value::Enum(color)) => usize::from(*color),
        _ => usize::from(WHITE),
    }
}

fn pattern_count(stack: &ItemStack) -> usize {
    match stack.component(BANNER_PATTERNS) {
        Some(Value::List(layers)) => layers.len(),
        _ => 0,
    }
}

fn generation(stack: &ItemStack) -> Option<i32> {
    match stack.component(WRITTEN_BOOK_CONTENT)?.field(GENERATION) {
        Value::Int(generation) => Some(*generation),
        _ => Some(0),
    }
}

fn explosion(
    shape: u16,
    colors: Vec<Value>,
    fades: Vec<Value>,
    trail: bool,
    twinkle: bool,
) -> Value {
    Value::Record(vec![
        Value::Enum(shape),
        Value::List(colors),
        Value::List(fades),
        Value::Bool(trail),
        Value::Bool(twinkle),
    ])
}

pub(super) fn rocket_matches(shell: &[u32], fuel: &[u32], star: &[u32], grid: &Grid) -> bool {
    if grid.ingredient_count() < 2 {
        return false;
    }
    let mut has_shell = false;
    let mut fuel_count = 0;
    for stack in grid.stacks() {
        if test(shell, stack) {
            if has_shell {
                return false;
            }
            has_shell = true;
        } else if test(fuel, stack) {
            fuel_count += 1;
            if fuel_count > MAX_FUEL {
                return false;
            }
        } else if !test(star, stack) {
            return false;
        }
    }
    has_shell && fuel_count >= 1
}

pub(super) fn rocket(
    fuel: &[u32],
    star: &[u32],
    result: &CraftedStack,
    grid: &Grid,
) -> Option<ItemStack> {
    let mut explosions = Vec::new();
    let mut fuel_count = 0;
    for stack in grid.stacks() {
        if test(fuel, stack) {
            fuel_count += 1;
        } else if test(star, stack)
            && let Some(explosion) = stack.component(FIREWORK_EXPLOSION)
        {
            explosions.push(explosion.clone());
        }
    }
    let fireworks = Value::Record(vec![Value::Int(fuel_count), Value::List(explosions)]);
    let id = component_id(FIREWORKS).expect("vanilla has fireworks");
    applied(result, Patch(vec![(id, Some(fireworks))]))
}

pub struct StarIngredients<'a> {
    pub shapes: &'a [(u16, Ingredient)],
    pub trail: &'a [u32],
    pub twinkle: &'a [u32],
    pub fuel: &'a [u32],
    pub dye: &'a [u32],
}

fn shape_of(shapes: &[(u16, Ingredient)], stack: &ItemStack) -> Option<u16> {
    shapes
        .iter()
        .find(|(_, ingredient)| test(ingredient, stack))
        .map(|(shape, _)| *shape)
}

pub(super) fn star_matches(star: &StarIngredients, grid: &Grid) -> bool {
    if grid.ingredient_count() < 2 {
        return false;
    }
    let (mut fuel, mut dye, mut shape, mut trail, mut twinkle) =
        (false, false, false, false, false);
    for stack in grid.stacks() {
        let once = |seen: &mut bool| !std::mem::replace(seen, true);
        let fits = if test(star.twinkle, stack) {
            once(&mut twinkle)
        } else if test(star.trail, stack) {
            once(&mut trail)
        } else if test(star.fuel, stack) {
            once(&mut fuel)
        } else if test(star.dye, stack) && stack.component(DYE).is_some() {
            dye = true;
            true
        } else {
            shape_of(star.shapes, stack).is_some() && once(&mut shape)
        };
        if !fits {
            return false;
        }
    }
    fuel && dye
}

pub(super) fn star(
    star: &StarIngredients,
    result: &CraftedStack,
    grid: &Grid,
) -> Option<ItemStack> {
    let mut shape = SMALL_BALL;
    let (mut twinkle, mut trail) = (false, false);
    let mut colors = Vec::new();
    for stack in grid.stacks() {
        if let Some(found) = shape_of(star.shapes, stack) {
            shape = found;
        } else if test(star.twinkle, stack) {
            twinkle = true;
        } else if test(star.trail, stack) {
            trail = true;
        } else if test(star.dye, stack) {
            colors.push(Value::Int(firework_color(dye_of(stack))));
        }
    }
    let mut made = created(result)?;
    made.set_component(
        FIREWORK_EXPLOSION,
        explosion(shape, colors, Vec::new(), trail, twinkle),
    );
    Some(made)
}

pub(super) fn fade_matches(target: &[u32], dye: &[u32], grid: &Grid) -> bool {
    if grid.ingredient_count() < 2 {
        return false;
    }
    let (mut has_dye, mut has_target) = (false, false);
    for stack in grid.stacks() {
        if test(dye, stack) && stack.component(DYE).is_some() {
            has_dye = true;
        } else if !test(target, stack) || std::mem::replace(&mut has_target, true) {
            return false;
        }
    }
    has_target && has_dye
}

pub(super) fn faded(
    target: &[u32],
    dye: &[u32],
    result: &CraftedStack,
    grid: &Grid,
) -> Option<ItemStack> {
    let mut fades = Vec::new();
    let mut found = None;
    for stack in grid.stacks() {
        if test(dye, stack) {
            fades.push(Value::Int(firework_color(dye_of(stack))));
        } else if test(target, stack) {
            found = Some(stack);
        }
    }
    let found = found.filter(|_| !fades.is_empty())?;
    let mut made = with_original(result, found, 0)?;
    let current = made
        .component(FIREWORK_EXPLOSION)
        .cloned()
        .unwrap_or_else(|| explosion(SMALL_BALL, Vec::new(), Vec::new(), false, false));
    let Value::Record(mut fields) = current else {
        unreachable!("a firework explosion is a record");
    };
    fields[2] = Value::List(fades);
    made.set_component(FIREWORK_EXPLOSION, Value::Record(fields));
    Some(made)
}

pub(super) fn book_matches(
    source: &[u32],
    material: &[u32],
    generations: (i32, i32),
    grid: &Grid,
) -> bool {
    if grid.ingredient_count() < 2 {
        return false;
    }
    let (mut has_source, mut has_material) = (false, false);
    for stack in grid.stacks() {
        if test(source, stack) {
            let copyable = generation(stack)
                .is_some_and(|generation| (generations.0..=generations.1).contains(&generation));
            if !copyable || std::mem::replace(&mut has_source, true) {
                return false;
            }
        } else if test(material, stack) {
            has_material = true;
        } else {
            return false;
        }
    }
    has_source && has_material
}

pub(super) fn book(
    source: &[u32],
    material: &[u32],
    result: &CraftedStack,
    grid: &Grid,
) -> Option<ItemStack> {
    let mut count = 0;
    let mut found: Option<&ItemStack> = None;
    for stack in grid.stacks() {
        if test(source, stack) && stack.component(WRITTEN_BOOK_CONTENT).is_some() {
            if found.is_some() {
                return None;
            }
            found = Some(stack);
        } else if test(material, stack) {
            count += 1;
        } else {
            return None;
        }
    }
    let found = found?;
    let Some(Value::Record(mut content)) = found.component(WRITTEN_BOOK_CONTENT).cloned() else {
        return None;
    };
    if let Value::Int(generation) = &mut content[GENERATION] {
        *generation += 1;
    }
    let mut copy = with_original(result, found, count - 1)?;
    copy.set_component(WRITTEN_BOOK_CONTENT, Value::Record(content));
    Some(copy)
}

pub(super) fn book_remaining(grid: &Grid) -> Vec<Option<ItemStack>> {
    let mut remaining = vec![None; grid.items.len()];
    for (slot, item) in grid.items.iter().enumerate() {
        let Some(stack) = item else {
            continue;
        };
        if let Some((remainder, count)) = crafting_remainder(stack.item) {
            remaining[slot] = Some(ItemStack::new(remainder, count, Patch::default()));
        } else if stack.component(WRITTEN_BOOK_CONTENT).is_some() {
            remaining[slot] = Some(stack.copy_with_count(1));
            break;
        }
    }
    remaining
}

pub(super) fn shield_matches(banner: &[u32], target: &[u32], grid: &Grid) -> bool {
    if grid.ingredient_count() != 2 {
        return false;
    }
    let (mut has_banner, mut has_target) = (false, false);
    for stack in grid.stacks() {
        if test(banner, stack) && banner_color(stack.item).is_some() {
            if std::mem::replace(&mut has_banner, true) {
                return false;
            }
        } else if !test(target, stack)
            || std::mem::replace(&mut has_target, true)
            || pattern_count(stack) > 0
        {
            return false;
        }
    }
    has_target && has_banner
}

pub(super) fn shield(
    banner: &[u32],
    target: &[u32],
    result: &CraftedStack,
    grid: &Grid,
) -> Option<ItemStack> {
    let mut patterns = None;
    let mut base = WHITE;
    let mut found = None;
    for stack in grid.stacks() {
        if test(banner, stack)
            && let Some(color) = banner_color(stack.item)
        {
            patterns = stack.component(BANNER_PATTERNS).cloned();
            base = color;
        } else if test(target, stack) {
            found = Some(stack);
        }
    }
    let mut decorated = with_original(result, found?, 0)?;
    let id = component_id(BANNER_PATTERNS).expect("vanilla has banner patterns");
    decorated.apply_components(&Patch(vec![(id, patterns)]));
    decorated.set_component(BASE_COLOR, Value::Enum(base));
    Some(decorated)
}

pub(super) fn banner_matches(banner: &[u32], grid: &Grid) -> bool {
    if grid.ingredient_count() != 2 {
        return false;
    }
    let mut color = None;
    let (mut has_source, mut has_target) = (false, false);
    for stack in grid.stacks() {
        let Some(this) = banner_color(stack.item).filter(|_| test(banner, stack)) else {
            return false;
        };
        if *color.get_or_insert(this) != this {
            return false;
        }
        let count = pattern_count(stack);
        if count > MAX_COPIED_PATTERNS {
            return false;
        }
        let seen = if count > 0 {
            &mut has_source
        } else {
            &mut has_target
        };
        if std::mem::replace(seen, true) {
            return false;
        }
    }
    has_source && has_target
}

pub(super) fn banner(result: &CraftedStack, grid: &Grid) -> Option<ItemStack> {
    let source = grid
        .stacks()
        .find(|stack| (1..=MAX_COPIED_PATTERNS).contains(&pattern_count(stack)))?;
    with_original(result, source, 0)
}

pub(super) fn banner_remaining(grid: &Grid) -> Vec<Option<ItemStack>> {
    grid.items
        .iter()
        .map(|item| {
            let stack = (*item)?;
            if let Some((remainder, count)) = crafting_remainder(stack.item) {
                return Some(ItemStack::new(remainder, count, Patch::default()));
            }
            (pattern_count(stack) > 0).then(|| stack.copy_with_count(1))
        })
        .collect()
}
