use calcite_data::packets::play::{clientbound, serverbound};
use calcite_nbt::Tag;

use super::Serverbound;
use crate::inbound::PacketError;
use crate::reader::{DecodeError, MAX_STRING, Reader};
use crate::writer::PacketWriter;

pub const MAX_SUGGESTION_COMMAND: usize = 32500;
pub const CHAT_ONLY_SUGGESTION_COMMAND: usize = 256;
const SUGGESTION_PACKET: &str = "minecraft:command_suggestion";

pub struct SuggestionEntry<'a> {
    pub text: &'a str,
    pub tooltip: Option<&'a Tag>,
}

pub fn command_suggestions(
    id: i32,
    start: i32,
    length: i32,
    entries: &[SuggestionEntry],
) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::COMMAND_SUGGESTIONS);
    packet
        .varint(id)
        .varint(start)
        .varint(length)
        .varint(i32::try_from(entries.len()).unwrap_or(i32::MAX));
    for entry in entries {
        packet
            .utf(entry.text, MAX_STRING)
            .expect("suggestions are shorter than commands");
        match entry.tooltip {
            Some(tooltip) => packet.bool(true).nbt(tooltip),
            None => packet.bool(false),
        };
    }
    packet.finish()
}

pub fn command_suggestion(id: i32, command: &str) -> Vec<u8> {
    let mut packet = PacketWriter::new(serverbound::COMMAND_SUGGESTION);
    packet.varint(id);
    packet
        .utf(command, MAX_SUGGESTION_COMMAND)
        .expect("test commands fit");
    packet.finish()
}

pub(super) fn read_command_suggestion(reader: &mut Reader) -> Result<Serverbound, DecodeError> {
    let read = |reader: &mut Reader| -> Result<Serverbound, DecodeError> {
        Ok(Serverbound::CommandSuggestion {
            id: reader.varint()?,
            command: reader.utf(MAX_SUGGESTION_COMMAND)?,
        })
    };
    let packet = read(reader).unwrap_or(Serverbound::UnreadCommandSuggestion);
    if let Serverbound::UnreadCommandSuggestion = packet {
        reader.rest();
    }
    Ok(packet)
}

pub fn unread_suggestion_failure() -> String {
    PacketError::Malformed {
        name: SUGGESTION_PACKET,
        cause: DecodeError::StringTooLong,
    }
    .java_message()
}
