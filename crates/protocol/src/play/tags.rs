use calcite_data::TagSet;
use calcite_data::packets::play::clientbound;

use crate::EncodeError;
use crate::reader::MAX_STRING;
use crate::writer::PacketWriter;

pub fn update_tags(tags: &TagSet) -> Result<Vec<u8>, EncodeError> {
    let mut packet = PacketWriter::new(clientbound::UPDATE_TAGS);
    let networked = tags.networked();
    packet.varint(networked.len() as i32);
    for registry in networked {
        packet.utf(registry.registry, MAX_STRING)?;
        packet.varint(registry.tags.len() as i32);
        for tag in &registry.tags {
            packet.utf(&tag.name, MAX_STRING)?;
            packet.varint(tag.entries.len() as i32);
            for &entry in &tag.entries {
                packet.varint(entry as i32);
            }
        }
    }
    Ok(packet.finish())
}
