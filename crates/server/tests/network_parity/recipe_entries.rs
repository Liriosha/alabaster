use calcite_items::ItemStack;
use calcite_protocol::{DecodeError, Reader};

const MAX_STRING: usize = 32767;

fn type_name(registry: &str, id: i32) -> Result<&'static str, DecodeError> {
    let names = calcite_data::registry(registry).expect("display registries exist");
    usize::try_from(id)
        .ok()
        .and_then(|id| names.name_of(id))
        .ok_or(DecodeError::BadEnum)
}

fn holder_set(reader: &mut Reader) -> Result<(), DecodeError> {
    match reader.varint()? {
        0 => reader.utf(MAX_STRING).map(|_| ()),
        count => (1..count).try_for_each(|_| reader.varint().map(|_| ())),
    }
}

fn slots(reader: &mut Reader, count: usize) -> Result<(), DecodeError> {
    (0..count).try_for_each(|_| slot(reader))
}

fn slot_list(reader: &mut Reader) -> Result<(), DecodeError> {
    let count = usize::try_from(reader.varint()?).map_err(|_| DecodeError::BadEnum)?;
    slots(reader, count)
}

fn slot(reader: &mut Reader) -> Result<(), DecodeError> {
    let kind = reader.varint()?;
    match type_name("minecraft:slot_display", kind)? {
        "minecraft:empty" | "minecraft:any_fuel" => Ok(()),
        "minecraft:with_any_potion" => slot(reader),
        "minecraft:only_with_component" => slot(reader).and_then(|()| reader.varint().map(|_| ())),
        "minecraft:item" => reader.varint().map(|_| ()),
        "minecraft:item_stack" => {
            reader.varint()?;
            reader.varint()?;
            ItemStack::read_wire_patch(reader).map(|_| ())
        }
        "minecraft:tag" => holder_set(reader),
        "minecraft:dyed" => slots(reader, 2),
        "minecraft:smithing_trim" => {
            slots(reader, 2).and_then(|()| calcite_items::read_trim_pattern(reader).map(|_| ()))
        }
        "minecraft:composite" => slot_list(reader),
        _ => Err(DecodeError::BadEnum),
    }
}

fn display(reader: &mut Reader) -> Result<(), DecodeError> {
    let kind = reader.varint()?;
    match type_name("minecraft:recipe_display", kind)? {
        "minecraft:crafting_shapeless" => slot_list(reader).and_then(|()| slots(reader, 2)),
        "minecraft:crafting_shaped" => {
            reader.varint()?;
            reader.varint()?;
            slot_list(reader).and_then(|()| slots(reader, 2))
        }
        "minecraft:furnace" => {
            slots(reader, 4)?;
            reader.varint()?;
            reader.f32().map(|_| ())
        }
        "minecraft:stonecutter" => slots(reader, 3),
        "minecraft:smithing" => slots(reader, 5),
        _ => Err(DecodeError::BadEnum),
    }
}

fn entry(reader: &mut Reader) -> Result<u32, DecodeError> {
    let id = u32::try_from(reader.varint()?).map_err(|_| DecodeError::BadEnum)?;
    display(reader)?;
    reader.varint()?;
    reader.varint()?;
    if reader.bool()? {
        let count = reader.varint()?;
        (0..count).try_for_each(|_| holder_set(reader))?;
    }
    reader.u8()?;
    Ok(id)
}

pub fn recipe_book_entry(bytes: &[u8]) -> Option<(u32, &[u8], &[u8])> {
    let mut reader = Reader::new(bytes);
    let id = entry(&mut reader).ok()?;
    let length = bytes.len() - reader.remaining();
    let (entry, after) = bytes.split_at(length);
    Some((id, entry, after))
}
