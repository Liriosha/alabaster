use calcite_data::packets::play::{clientbound, serverbound};

use super::Serverbound;
use super::join::{SpawnInfo, write_spawn_info};
use crate::reader::{DecodeError, Reader};
use crate::writer::{EncodeError, PacketWriter};

pub const PERFORM_RESPAWN: i32 = 0;

pub struct EffectUpdate {
    pub entity_id: i32,
    pub effect: i32,
    pub amplifier: i32,
    pub duration: i32,
    pub flags: u8,
}

pub fn update_mob_effect(update: &EffectUpdate) -> Vec<u8> {
    PacketWriter::new(clientbound::UPDATE_MOB_EFFECT)
        .varint(update.entity_id)
        .varint(update.effect)
        .varint(update.amplifier)
        .varint(update.duration)
        .u8(update.flags)
        .finish()
}

pub fn remove_mob_effect(entity_id: i32, effect: i32) -> Vec<u8> {
    PacketWriter::new(clientbound::REMOVE_MOB_EFFECT)
        .varint(entity_id)
        .varint(effect)
        .finish()
}

pub struct DamageEvent {
    pub entity_id: i32,
    pub damage_type: i32,
    pub cause: Option<i32>,
    pub direct: Option<i32>,
    pub position: Option<[f64; 3]>,
}

pub fn damage_event(event: &DamageEvent) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::DAMAGE_EVENT);
    packet
        .varint(event.entity_id)
        .varint(event.damage_type)
        .varint(event.cause.map_or(0, |id| id + 1))
        .varint(event.direct.map_or(0, |id| id + 1))
        .bool(event.position.is_some());
    if let Some([x, y, z]) = event.position {
        packet.f64(x).f64(y).f64(z);
    }
    packet.finish()
}

pub fn animate(entity_id: i32, action: u8) -> Vec<u8> {
    PacketWriter::new(clientbound::ANIMATE)
        .varint(entity_id)
        .u8(action)
        .finish()
}

pub fn hurt_animation(entity_id: i32, yaw: f32) -> Vec<u8> {
    PacketWriter::new(clientbound::HURT_ANIMATION)
        .varint(entity_id)
        .f32(yaw)
        .finish()
}

pub fn player_combat_enter() -> Vec<u8> {
    PacketWriter::new(clientbound::PLAYER_COMBAT_ENTER).finish()
}

pub fn player_combat_end(duration: i32) -> Vec<u8> {
    PacketWriter::new(clientbound::PLAYER_COMBAT_END)
        .varint(duration)
        .finish()
}

pub fn player_combat_kill(
    entity_id: i32,
    message: &calcite_nbt::Tag,
) -> Result<Vec<u8>, EncodeError> {
    Ok(PacketWriter::new(clientbound::PLAYER_COMBAT_KILL)
        .varint(entity_id)
        .checked_nbt(message)?
        .finish())
}

pub fn respawn(spawn: &SpawnInfo, data_to_keep: u8) -> Result<Vec<u8>, EncodeError> {
    let mut packet = PacketWriter::new(clientbound::RESPAWN);
    write_spawn_info(&mut packet, spawn)?;
    packet.u8(data_to_keep);
    Ok(packet.finish())
}

pub fn client_command(action: i32) -> Vec<u8> {
    PacketWriter::new(serverbound::CLIENT_COMMAND)
        .varint(action)
        .finish()
}

pub(super) fn read_client_command(reader: &mut Reader) -> Result<Serverbound, DecodeError> {
    Ok(Serverbound::ClientCommand(reader.varint()?))
}
