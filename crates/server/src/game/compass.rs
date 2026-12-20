use std::sync::LazyLock;

use calcite_data::{BlockState, entry_id, poi_types};
use calcite_items::{ItemStack, Value};

use crate::world::Level;

const ITEMS: &str = "minecraft:item";
const BLOCKS: &str = "minecraft:block";
const COMPASS: &str = "minecraft:compass";
const LODESTONE_TRACKER: &str = "minecraft:lodestone_tracker";
const LODESTONE: &str = "minecraft:lodestone";

static LODESTONE_POI: LazyLock<Option<u16>> = LazyLock::new(|| {
    poi_types()
        .iter()
        .position(|kind| kind.name == LODESTONE)
        .map(|index| index as u16)
});

fn tracked_lodestone(tracker: &Value) -> Option<(&str, [i32; 3])> {
    let Value::Record(fields) = tracker else {
        return None;
    };
    let [Value::Record(target), Value::Bool(true)] = fields.as_slice() else {
        return None;
    };
    match target.as_slice() {
        [Value::String(dimension), Value::List(pos)] => match pos.as_slice() {
            [Value::Int(x), Value::Int(y), Value::Int(z)] => Some((dimension, [*x, *y, *z])),
            _ => None,
        },
        _ => None,
    }
}

pub fn lodestone_tick(stack: &ItemStack, level: &Level) -> Option<ItemStack> {
    let (dimension, pos) = tracked_lodestone(stack.component(LODESTONE_TRACKER)?)?;
    if dimension != level.name {
        return None;
    }
    if level.is_in_world_bounds(pos)
        && LODESTONE_POI.is_some()
        && level.poi.borrow_mut().type_at(pos) == *LODESTONE_POI
    {
        return None;
    }
    let mut lost = stack.clone();
    lost.set_component(
        LODESTONE_TRACKER,
        Value::Record(vec![Value::Absent, Value::Bool(true)]),
    );
    Some(lost)
}

pub fn lock_onto(stack: &mut ItemStack, dimension: &str, [x, y, z]: [i32; 3]) {
    let target = Value::Record(vec![
        Value::String(dimension.to_owned()),
        Value::List(vec![Value::Int(x), Value::Int(y), Value::Int(z)]),
    ]);
    stack.set_component(
        LODESTONE_TRACKER,
        Value::Record(vec![target, Value::Bool(true)]),
    );
}

pub fn is_lodestone(state: BlockState) -> bool {
    entry_id(BLOCKS, LODESTONE) == Some(u32::from(state.block().id()))
}

pub fn is_compass(stack: &ItemStack) -> bool {
    Some(stack.item) == entry_id(ITEMS, COMPASS)
}
