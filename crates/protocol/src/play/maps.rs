use calcite_data::packets::play::clientbound;

use crate::component::Component;
use crate::writer::PacketWriter;

pub struct WireDecoration<'a> {
    pub kind: u32,
    pub x: i8,
    pub y: i8,
    pub rotation: i8,
    pub name: Option<&'a Component>,
}

pub struct ColorPatch<'a> {
    pub start_x: u8,
    pub start_y: u8,
    pub width: u8,
    pub height: u8,
    pub colors: &'a [u8],
}

pub fn map_item_data(
    map_id: i32,
    scale: i8,
    locked: bool,
    decorations: Option<&[WireDecoration]>,
    patch: Option<&ColorPatch>,
) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::MAP_ITEM_DATA);
    packet
        .varint(map_id)
        .u8(scale as u8)
        .bool(locked)
        .bool(decorations.is_some());
    if let Some(decorations) = decorations {
        packet.varint(decorations.len() as i32);
        for decoration in decorations {
            packet
                .varint(decoration.kind as i32)
                .u8(decoration.x as u8)
                .u8(decoration.y as u8)
                .u8(decoration.rotation as u8)
                .bool(decoration.name.is_some());
            if let Some(name) = decoration.name {
                packet.nbt(&name.to_nbt());
            }
        }
    }
    match patch {
        Some(patch) => {
            packet
                .u8(patch.width)
                .u8(patch.height)
                .u8(patch.start_x)
                .u8(patch.start_y)
                .varint(patch.colors.len() as i32)
                .bytes(patch.colors);
        }
        None => {
            packet.u8(0);
        }
    }
    packet.finish()
}
