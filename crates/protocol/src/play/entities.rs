use calcite_data::packets::play::clientbound;

use super::entity::{Particle, write_particle, write_particles};
use crate::writer::PacketWriter;

const BYTE_SERIALIZER: i32 = 0;
const INT_SERIALIZER: i32 = 1;
const FLOAT_SERIALIZER: i32 = 3;
const OPTIONAL_COMPONENT_SERIALIZER: i32 = 6;
const ITEM_STACK_SERIALIZER: i32 = 7;
const BOOLEAN_SERIALIZER: i32 = 8;
const BLOCK_POS_SERIALIZER: i32 = 10;
const BLOCK_STATE_SERIALIZER: i32 = 14;
const POSE_SERIALIZER: i32 = 20;
const MAX_STRING_CHARS: usize = 32767;
const EMPTY_VALUE: u8 = 0;
const ENTITY_DATA_END: u8 = 0xff;

#[derive(Debug, Clone, PartialEq)]
pub enum EntityValue {
    Byte(u8),
    Int(i32),
    Float(f32),
    Bool(bool),
    BlockPos(i64),
    BlockState(i32),
    Pose(i32),
    Name(Option<calcite_nbt::Tag>),
    Item(Vec<u8>),
    Empty(i32),
    Id(i32, i32),
    Particle(Particle),
    Particles(Vec<Particle>),
    Villager(i32, [i32; 3]),
    PresentBlockPos(i32, i64),
    Floats3(i32, [f32; 3]),
    Floats4(i32, [f32; 4]),
    Text(i32, String),
    Component(i32, calcite_nbt::Tag),
    Raw(i32, Vec<u8>),
}

pub fn set_entity_values(entity_id: i32, values: &[(u8, &EntityValue)]) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::SET_ENTITY_DATA);
    packet.varint(entity_id);
    for &(index, value) in values {
        packet.u8(index);
        match value {
            EntityValue::Byte(value) => packet.varint(BYTE_SERIALIZER).u8(*value),
            EntityValue::Int(value) => packet.varint(INT_SERIALIZER).varint(*value),
            EntityValue::Float(value) => packet.varint(FLOAT_SERIALIZER).f32(*value),
            EntityValue::Bool(value) => packet.varint(BOOLEAN_SERIALIZER).bool(*value),
            EntityValue::BlockPos(value) => packet.varint(BLOCK_POS_SERIALIZER).i64(*value),
            EntityValue::BlockState(value) => packet.varint(BLOCK_STATE_SERIALIZER).varint(*value),
            EntityValue::Pose(value) => packet.varint(POSE_SERIALIZER).varint(*value),
            EntityValue::Name(name) => {
                packet
                    .varint(OPTIONAL_COMPONENT_SERIALIZER)
                    .bool(name.is_some());
                if let Some(name) = name {
                    packet.nbt(name);
                }
                &mut packet
            }
            EntityValue::Item(item) => packet.varint(ITEM_STACK_SERIALIZER).bytes(item),
            EntityValue::Empty(serializer) => packet.varint(*serializer).u8(EMPTY_VALUE),
            EntityValue::Id(serializer, id) => packet.varint(*serializer).varint(*id),
            EntityValue::Particle(particle) => write_particle(&mut packet, particle),
            EntityValue::Particles(particles) => write_particles(&mut packet, particles),
            EntityValue::Villager(serializer, [kind, profession, level]) => packet
                .varint(*serializer)
                .varint(*kind)
                .varint(*profession)
                .varint(*level),
            EntityValue::PresentBlockPos(serializer, pos) => {
                packet.varint(*serializer).bool(true).i64(*pos)
            }
            EntityValue::Floats3(serializer, [x, y, z]) => {
                packet.varint(*serializer).f32(*x).f32(*y).f32(*z)
            }
            EntityValue::Floats4(serializer, [x, y, z, w]) => {
                packet.varint(*serializer).f32(*x).f32(*y).f32(*z).f32(*w)
            }
            EntityValue::Text(serializer, text) => {
                packet.varint(*serializer);
                packet
                    .utf(text, MAX_STRING_CHARS)
                    .expect("entity data strings stay within the protocol limit")
            }
            EntityValue::Component(serializer, component) => {
                packet.varint(*serializer).nbt(component)
            }
            EntityValue::Raw(serializer, bytes) => packet.varint(*serializer).bytes(bytes),
        };
    }
    packet.u8(ENTITY_DATA_END).finish()
}

pub fn take_item_entity(item_id: i32, player_id: i32, amount: i32) -> Vec<u8> {
    PacketWriter::new(clientbound::TAKE_ITEM_ENTITY)
        .varint(item_id)
        .varint(player_id)
        .varint(amount)
        .finish()
}
