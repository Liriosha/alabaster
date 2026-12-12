use calcite_data::packets::play::clientbound;
use calcite_nbt::Tag;

use crate::reader::MAX_STRING;
use crate::writer::PacketWriter;

const ADD: u8 = 0;
const REMOVE: u8 = 1;
const CHANGE: u8 = 2;
const BLANK: i32 = 0;
const STYLED: i32 = 1;
const FIXED: i32 = 2;
const SHORT_STRINGS: &str =
    "scoreboard names come from commands, which are shorter than packet strings";

pub enum NumberFormat {
    Blank,
    Styled(Tag),
    Fixed(Tag),
}

pub struct ObjectiveDisplay {
    pub display_name: Tag,
    pub render_type: i32,
    pub number_format: Option<NumberFormat>,
}

pub fn add_objective(name: &str, display: &ObjectiveDisplay) -> Vec<u8> {
    objective(name, ADD, Some(display))
}

pub fn change_objective(name: &str, display: &ObjectiveDisplay) -> Vec<u8> {
    objective(name, CHANGE, Some(display))
}

pub fn remove_objective(name: &str) -> Vec<u8> {
    objective(name, REMOVE, None)
}

fn objective(name: &str, method: u8, display: Option<&ObjectiveDisplay>) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::SET_OBJECTIVE);
    packet
        .utf(name, MAX_STRING)
        .expect(SHORT_STRINGS)
        .u8(method);
    if let Some(display) = display {
        packet
            .nbt(&display.display_name)
            .varint(display.render_type);
        number_format(&mut packet, display.number_format.as_ref());
    }
    packet.finish()
}

pub fn set_score(
    owner: &str,
    objective: &str,
    value: i32,
    display: Option<&Tag>,
    format: Option<&NumberFormat>,
) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::SET_SCORE);
    packet
        .utf(owner, MAX_STRING)
        .expect(SHORT_STRINGS)
        .utf(objective, MAX_STRING)
        .expect(SHORT_STRINGS)
        .varint(value)
        .bool(display.is_some());
    if let Some(display) = display {
        packet.nbt(display);
    }
    number_format(&mut packet, format);
    packet.finish()
}

pub fn reset_score(owner: &str, objective: Option<&str>) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::RESET_SCORE);
    packet
        .utf(owner, MAX_STRING)
        .expect(SHORT_STRINGS)
        .bool(objective.is_some());
    if let Some(objective) = objective {
        packet.utf(objective, MAX_STRING).expect(SHORT_STRINGS);
    }
    packet.finish()
}

pub fn set_display_objective(slot: i32, objective: &str) -> Vec<u8> {
    PacketWriter::new(clientbound::SET_DISPLAY_OBJECTIVE)
        .varint(slot)
        .utf(objective, MAX_STRING)
        .expect(SHORT_STRINGS)
        .finish()
}

fn number_format(packet: &mut PacketWriter, format: Option<&NumberFormat>) {
    packet.bool(format.is_some());
    match format {
        None => {}
        Some(NumberFormat::Blank) => {
            packet.varint(BLANK);
        }
        Some(NumberFormat::Styled(style)) => {
            packet.varint(STYLED).nbt(style);
        }
        Some(NumberFormat::Fixed(contents)) => {
            packet.varint(FIXED).nbt(contents);
        }
    }
}
