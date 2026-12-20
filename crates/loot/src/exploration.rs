use calcite_data::entry_id;
use calcite_items::{ItemStack, Value};

use crate::context::{ExplorationRequest, LootContext};
use crate::random::LootRandom;

const MAP_ID: &str = "minecraft:map_id";
const MAP_DECORATIONS: &str = "minecraft:map_decorations";
const DECORATION_TYPES: &str = "minecraft:map_decoration_type";
const TARGET_KEY: &str = "+";
const TARGET_ROTATION: f32 = 180.0;

pub struct FoundMap {
    pub map_id: i32,
    pub target: [i32; 3],
}

pub fn exploration_map<R: LootRandom>(
    mut stack: ItemStack,
    request: ExplorationRequest<'_>,
    context: &mut LootContext<'_, R>,
) -> ItemStack {
    if stack.is_empty() {
        return stack;
    }
    let Some(found) = context.params.level.exploration_map(&request) else {
        return stack;
    };
    stack.set_component(MAP_ID, Value::Int(found.map_id));
    add_target_decoration(&mut stack, found.target, request.decoration);
    stack
}

fn add_target_decoration(stack: &mut ItemStack, [x, _, z]: [i32; 3], decoration: &str) {
    let kind =
        entry_id(DECORATION_TYPES, decoration).expect("the loot tables name known map decorations");
    let entry = Value::Record(vec![
        Value::Reference(kind),
        Value::Double(f64::from(x)),
        Value::Double(f64::from(z)),
        Value::Float(TARGET_ROTATION),
    ]);
    let key = Value::String(TARGET_KEY.to_owned());
    let mut entries = match stack.component(MAP_DECORATIONS) {
        Some(Value::Map(entries)) => entries.clone(),
        _ => Vec::new(),
    };
    match entries.iter_mut().find(|(existing, _)| *existing == key) {
        Some((_, value)) => *value = entry,
        None => entries.push((key, entry)),
    }
    stack.set_component(MAP_DECORATIONS, Value::Map(entries));
}
