use calcite_data::packets::play::clientbound;

use crate::reader::MAX_STRING;
use crate::writer::{EncodeError, PacketWriter};

const BYTE_SERIALIZER: i32 = 0;
const INT_SERIALIZER: i32 = 1;
const FLOAT_SERIALIZER: i32 = 3;
const OPTIONAL_COMPONENT_SERIALIZER: i32 = 6;
const BOOLEAN_SERIALIZER: i32 = 8;
const OPTIONAL_BLOCK_POS_SERIALIZER: i32 = 11;
const PARTICLE_SERIALIZER: i32 = 16;
const PARTICLES_SERIALIZER: i32 = 17;
const OPTIONAL_UNSIGNED_INT_SERIALIZER: i32 = 19;
const POSE_SERIALIZER: i32 = 20;
const ARM_SERIALIZER: i32 = 42;
const ENTITY_DATA_END: u8 = 0xff;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Particle {
    pub kind: i32,
    pub color: Option<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DataValue {
    Byte(u8),
    Int(i32),
    Float(f32),
    Boolean(bool),
    Particles(Vec<Particle>),
    Pose(i32),
    Arm(i32),
    OptionalBlockPos(Option<i64>),
    OptionalComponent(Option<calcite_nbt::Tag>),
    OptionalUnsignedInt(Option<i32>),
}

pub fn player_look_at(
    from_eyes: bool,
    [x, y, z]: [f64; 3],
    entity: Option<(i32, bool)>,
) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::PLAYER_LOOK_AT);
    packet
        .varint(i32::from(from_eyes))
        .f64(x)
        .f64(y)
        .f64(z)
        .bool(entity.is_some());
    if let Some((id, to_eyes)) = entity {
        packet.varint(id).varint(i32::from(to_eyes));
    }
    packet.finish()
}

pub fn show_dialog(dialog: i32) -> Vec<u8> {
    PacketWriter::new(clientbound::SHOW_DIALOG)
        .varint(dialog + 1)
        .finish()
}

pub fn show_inline_dialog(dialog: &calcite_nbt::Tag) -> Vec<u8> {
    PacketWriter::new(clientbound::SHOW_DIALOG)
        .varint(0)
        .nbt(dialog)
        .finish()
}

pub fn clear_dialog() -> Vec<u8> {
    PacketWriter::new(clientbound::CLEAR_DIALOG).finish()
}

pub fn set_camera(entity_id: i32) -> Vec<u8> {
    PacketWriter::new(clientbound::SET_CAMERA)
        .varint(entity_id)
        .finish()
}

pub fn player_rotation(y_rot: f32, relative_y: bool, x_rot: f32, relative_x: bool) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::PLAYER_ROTATION);
    packet
        .f32(y_rot)
        .bool(relative_y)
        .f32(x_rot)
        .bool(relative_x);
    packet.finish()
}

pub fn swing_animation(entity_id: i32, hand: i32, animation: i32, duration: i32) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::SWING_ANIMATION);
    packet
        .varint(entity_id)
        .varint(hand)
        .varint(animation)
        .varint(duration);
    packet.finish()
}

pub fn set_entity_data(entity_id: i32, values: &[(u8, DataValue)]) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::SET_ENTITY_DATA);
    packet.varint(entity_id);
    for (index, value) in values {
        packet.u8(*index);
        match value {
            DataValue::Byte(value) => packet.varint(BYTE_SERIALIZER).u8(*value),
            DataValue::Int(value) => packet.varint(INT_SERIALIZER).varint(*value),
            DataValue::Float(value) => packet.varint(FLOAT_SERIALIZER).f32(*value),
            DataValue::Boolean(value) => packet.varint(BOOLEAN_SERIALIZER).bool(*value),
            DataValue::Particles(particles) => write_particles(&mut packet, particles),
            DataValue::Pose(value) => packet.varint(POSE_SERIALIZER).varint(*value),
            DataValue::Arm(value) => packet.varint(ARM_SERIALIZER).varint(*value),
            DataValue::OptionalBlockPos(None) => {
                packet.varint(OPTIONAL_BLOCK_POS_SERIALIZER).bool(false)
            }
            DataValue::OptionalBlockPos(Some(value)) => packet
                .varint(OPTIONAL_BLOCK_POS_SERIALIZER)
                .bool(true)
                .i64(*value),
            DataValue::OptionalComponent(None) => {
                packet.varint(OPTIONAL_COMPONENT_SERIALIZER).bool(false)
            }
            DataValue::OptionalComponent(Some(name)) => packet
                .varint(OPTIONAL_COMPONENT_SERIALIZER)
                .bool(true)
                .nbt(name),
            DataValue::OptionalUnsignedInt(value) => packet
                .varint(OPTIONAL_UNSIGNED_INT_SERIALIZER)
                .varint(value.map_or(0, |value| value + 1)),
        };
    }
    packet.u8(ENTITY_DATA_END).finish()
}

fn write_options<'a>(packet: &'a mut PacketWriter, particle: &Particle) -> &'a mut PacketWriter {
    packet.varint(particle.kind);
    if let Some(color) = particle.color {
        packet.i32(color);
    }
    packet
}

pub(super) fn write_particle<'a>(
    packet: &'a mut PacketWriter,
    particle: &Particle,
) -> &'a mut PacketWriter {
    write_options(packet.varint(PARTICLE_SERIALIZER), particle)
}

pub(super) fn write_particles<'a>(
    packet: &'a mut PacketWriter,
    particles: &[Particle],
) -> &'a mut PacketWriter {
    packet
        .varint(PARTICLES_SERIALIZER)
        .varint(particles.len() as i32);
    for particle in particles {
        write_options(packet, particle);
    }
    packet
}

pub struct AttributeSnapshot<'a> {
    pub attribute: i32,
    pub base: f64,
    pub modifiers: &'a [AttributeModifier<'a>],
}

pub struct AttributeModifier<'a> {
    pub id: &'a str,
    pub amount: f64,
    pub operation: i32,
}

pub fn update_attributes(
    entity_id: i32,
    attributes: &[AttributeSnapshot],
) -> Result<Vec<u8>, EncodeError> {
    let mut packet = PacketWriter::new(clientbound::UPDATE_ATTRIBUTES);
    packet.varint(entity_id).varint(attributes.len() as i32);
    for attribute in attributes {
        packet
            .varint(attribute.attribute)
            .f64(attribute.base)
            .varint(attribute.modifiers.len() as i32);
        for modifier in attribute.modifiers {
            packet
                .utf(modifier.id, MAX_STRING)?
                .f64(modifier.amount)
                .varint(modifier.operation);
        }
    }
    Ok(packet.finish())
}
