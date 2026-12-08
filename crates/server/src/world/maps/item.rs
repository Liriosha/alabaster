use calcite_data::{entry_id, item_interaction};
use calcite_items::{ItemStack, Patch, Value};

use super::data::MapData;
use super::store::MapStore;

const ITEMS: &str = "minecraft:item";
const MAP_ID: &str = "minecraft:map_id";
const FILLED_MAP: &str = "minecraft:filled_map";
const MAP_POST_PROCESSING: &str = "minecraft:map_post_processing";
const LOCK: u16 = 0;

pub struct NewMap<'a> {
    pub origin: [i32; 2],
    pub scale: i8,
    pub tracking_position: bool,
    pub unlimited_tracking: bool,
    pub dimension: &'a str,
}

pub fn filled_map_item() -> u32 {
    entry_id(ITEMS, FILLED_MAP).expect("vanilla has filled maps")
}

pub fn is_map(stack: &ItemStack) -> bool {
    item_interaction(stack.item).map
}

pub fn create_map(store: &mut MapStore, new: NewMap) -> ItemStack {
    let mut stack = ItemStack::new(filled_map_item(), 1, Patch::default());
    let [x, z] = new.origin.map(f64::from);
    let map = MapData::create_fresh(
        x,
        z,
        new.scale,
        new.tracking_position,
        new.unlimited_tracking,
        new.dimension,
    );
    let id = store.create(map);
    stack.set_component(MAP_ID, Value::Int(id));
    stack
}

pub fn map_id(stack: &ItemStack) -> Option<i32> {
    match stack.component(MAP_ID) {
        Some(Value::Int(id)) => Some(*id),
        _ => None,
    }
}

pub fn same_map(stack: &ItemStack, item: u32, id: Option<i32>) -> bool {
    stack.item == item && map_id(stack) == id
}

pub fn post_process(stack: &mut ItemStack, store: &mut MapStore) {
    if !is_map(stack) {
        return;
    }
    let Some(Value::Enum(kind)) = stack.component(MAP_POST_PROCESSING).cloned() else {
        return;
    };
    stack.remove_component(MAP_POST_PROCESSING);
    let Some(id) = map_id(stack) else {
        return;
    };
    let Some(map) = store.get(id) else {
        return;
    };
    let processed = if kind == LOCK {
        map.locked_copy()
    } else {
        map.scaled()
    };
    let id = store.create(processed);
    stack.set_component(MAP_ID, Value::Int(id));
}
