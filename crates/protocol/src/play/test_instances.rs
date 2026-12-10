use calcite_data::packets::play::{clientbound, serverbound};
use calcite_nbt::{Accounter, Tag};

use super::Serverbound;
use super::interaction::{pack_position, unpack_block_position};
use crate::reader::{DecodeError, MAX_STRING, Reader};
use crate::writer::PacketWriter;

const ACTIONS: i32 = 7;
const ROTATIONS: i32 = 4;
const STATUSES: i32 = 3;
const COMPONENT_QUOTA: u64 = 2_097_152;

#[derive(Debug, Clone, PartialEq)]
pub struct TestInstanceAction {
    pub pos: [i32; 3],
    pub action: i32,
    pub test: Option<String>,
    pub size: [i32; 3],
    pub rotation: i32,
    pub ignore_entities: bool,
    pub status: i32,
    pub error_message: Option<Tag>,
}

fn zero_out_of_bounds(value: i32, count: i32) -> i32 {
    if (0..count).contains(&value) {
        value
    } else {
        0
    }
}

fn read_component(reader: &mut Reader) -> Result<Tag, DecodeError> {
    let mut accounter = Accounter::new(COMPONENT_QUOTA);
    let (tag, size) = calcite_nbt::read_any_prefix(reader.upcoming(), &mut accounter)
        .map_err(|_| DecodeError::BadNbt)?;
    reader.bytes(size)?;
    tag.ok_or(DecodeError::BadNbt)
}

pub(super) fn read_test_instance_block_action(
    reader: &mut Reader,
) -> Result<Serverbound, DecodeError> {
    let pos = unpack_block_position(reader.i64()?);
    let action = zero_out_of_bounds(reader.varint()?, ACTIONS);
    let test = if reader.bool()? {
        Some(reader.identifier()?)
    } else {
        None
    };
    let size = [reader.varint()?, reader.varint()?, reader.varint()?];
    let rotation = reader.varint()?.rem_euclid(ROTATIONS);
    let ignore_entities = reader.bool()?;
    let status = zero_out_of_bounds(reader.varint()?, STATUSES);
    let error_message = if reader.bool()? {
        Some(read_component(reader)?)
    } else {
        None
    };
    Ok(Serverbound::TestInstanceBlockAction(Box::new(
        TestInstanceAction {
            pos,
            action,
            test,
            size,
            rotation,
            ignore_entities,
            status,
            error_message,
        },
    )))
}

pub fn test_instance_block_action(action: &TestInstanceAction) -> Vec<u8> {
    let mut packet = PacketWriter::new(serverbound::TEST_INSTANCE_BLOCK_ACTION);
    packet
        .i64(pack_position(action.pos))
        .varint(action.action)
        .bool(action.test.is_some());
    if let Some(test) = &action.test {
        packet.utf(test, MAX_STRING).expect("a test id fits");
    }
    packet
        .varint(action.size[0])
        .varint(action.size[1])
        .varint(action.size[2]);
    packet
        .varint(action.rotation)
        .bool(action.ignore_entities)
        .varint(action.status)
        .bool(action.error_message.is_some());
    if let Some(message) = &action.error_message {
        packet.nbt(message);
    }
    packet.finish()
}

pub fn test_instance_block_status(status: &Tag, size: Option<[i32; 3]>) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::TEST_INSTANCE_BLOCK_STATUS);
    packet.nbt(status).bool(size.is_some());
    if let Some([x, y, z]) = size {
        packet.varint(x).varint(y).varint(z);
    }
    packet.finish()
}
