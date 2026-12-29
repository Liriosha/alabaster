use calcite_items::{ItemStack, Stored, Value, component_id, decode_component, encode_component};
use calcite_nbt::{Compound, Tag};

const CAN_BREAK: &str = "minecraft:can_break";
const SAVED: &str = "can_break";

fn id() -> u16 {
    component_id(CAN_BREAK).expect("vanilla has the can_break component")
}

pub fn of_item(stack: &ItemStack) -> Option<Value> {
    stack.component(CAN_BREAK).cloned()
}

pub fn load(tag: &Compound) -> Option<Value> {
    decode_component(&Stored, id(), tag.get(SAVED)?)
        .into_result()
        .ok()
}

pub fn save(can_break: Option<&Value>, put: &mut impl FnMut(&str, Tag)) {
    if let Some(value) = can_break {
        put(SAVED, encode_component(id(), value));
    }
}
