use calcite_data::packets::play::clientbound;
use calcite_lighting::{DataLayer, LAYER_BYTES, LevelLightEngine, LightLayer};
use calcite_protocol::PacketWriter;

use super::changes::{Filters, SectionBits};

const LAYERS: [LightLayer; 2] = [LightLayer::Sky, LightLayer::Block];

pub fn light_update(engine: &LevelLightEngine, (x, z): (i32, i32), filters: &Filters) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::LIGHT_UPDATE);
    packet.varint(x).varint(z);
    write_light_data(&mut packet, engine, (x, z), Some(filters));
    packet.finish()
}

pub fn write_light_data(
    packet: &mut PacketWriter,
    engine: &LevelLightEngine,
    (x, z): (i32, i32),
    filters: Option<&Filters>,
) {
    let count = (engine.max_light_section() - engine.min_light_section()) as usize;
    let mut masks: [SectionBits; 4] = Default::default();
    let mut layers: [Vec<&DataLayer>; 2] = [Vec::new(), Vec::new()];
    for index in 0..count {
        for (slot, layer) in LAYERS.into_iter().enumerate() {
            let wanted = filters.is_none_or(|filters| filter(filters, layer).contains(index));
            let section_y = engine.min_light_section() + index as i32;
            let Some(data) = engine.data_layer(layer, x, section_y, z).filter(|_| wanted) else {
                continue;
            };
            if data.is_empty() {
                masks[2 + slot].insert(index);
            } else {
                masks[slot].insert(index);
                layers[slot].push(data);
            }
        }
    }
    for mask in &masks {
        let bytes = mask.to_bytes();
        packet.varint(bytes.len() as i32).bytes(&bytes);
    }
    for list in layers {
        packet.varint(list.len() as i32);
        for layer in list {
            packet.varint(LAYER_BYTES as i32);
            match layer.raw() {
                Some(bytes) => packet.bytes(bytes),
                None => packet.bytes(&layer.to_bytes()),
            };
        }
    }
}

fn filter(filters: &Filters, layer: LightLayer) -> &SectionBits {
    match layer {
        LightLayer::Sky => &filters.sky,
        LightLayer::Block => &filters.block,
    }
}
