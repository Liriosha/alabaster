use calcite_data::packets::play::clientbound;

use crate::reader::MAX_STRING;
use crate::writer::PacketWriter;

pub const REQUEST_STATS: i32 = 1;
pub const REQUEST_GAME_RULE_VALUES: i32 = 2;

pub struct StatValue {
    pub kind: i32,
    pub value: i32,
    pub count: i32,
}

pub fn award_stats(stats: &[StatValue]) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::AWARD_STATS);
    packet.varint(stats.len() as i32);
    for stat in stats {
        packet
            .varint(stat.kind)
            .varint(stat.value)
            .varint(stat.count);
    }
    packet.finish()
}

pub fn game_rule_values(rules: &[(String, String)]) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::GAME_RULE_VALUES);
    packet.varint(rules.len() as i32);
    for (name, value) in rules {
        packet
            .utf(name, MAX_STRING)
            .expect("rule names are short")
            .utf(value, MAX_STRING)
            .expect("rule values are short");
    }
    packet.finish()
}
