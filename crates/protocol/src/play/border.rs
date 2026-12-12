use calcite_data::packets::play::clientbound;

use crate::writer::PacketWriter;

pub struct Border {
    pub center_x: f64,
    pub center_z: f64,
    pub size: f64,
    pub lerp_target: f64,
    pub lerp_time: i64,
    pub absolute_max_size: i32,
    pub warning_blocks: i32,
    pub warning_time: i32,
}

pub fn initialize_border(border: &Border) -> Vec<u8> {
    PacketWriter::new(clientbound::INITIALIZE_BORDER)
        .f64(border.center_x)
        .f64(border.center_z)
        .f64(border.size)
        .f64(border.lerp_target)
        .varlong(border.lerp_time)
        .varint(border.absolute_max_size)
        .varint(border.warning_blocks)
        .varint(border.warning_time)
        .finish()
}

pub fn set_border_size(size: f64) -> Vec<u8> {
    PacketWriter::new(clientbound::SET_BORDER_SIZE)
        .f64(size)
        .finish()
}

pub fn set_border_lerp_size(old_size: f64, new_size: f64, lerp_time: i64) -> Vec<u8> {
    PacketWriter::new(clientbound::SET_BORDER_LERP_SIZE)
        .f64(old_size)
        .f64(new_size)
        .varlong(lerp_time)
        .finish()
}

pub fn set_border_center(x: f64, z: f64) -> Vec<u8> {
    PacketWriter::new(clientbound::SET_BORDER_CENTER)
        .f64(x)
        .f64(z)
        .finish()
}

pub fn set_border_warning_delay(ticks: i32) -> Vec<u8> {
    PacketWriter::new(clientbound::SET_BORDER_WARNING_DELAY)
        .varint(ticks)
        .finish()
}

pub fn set_border_warning_distance(blocks: i32) -> Vec<u8> {
    PacketWriter::new(clientbound::SET_BORDER_WARNING_DISTANCE)
        .varint(blocks)
        .finish()
}
