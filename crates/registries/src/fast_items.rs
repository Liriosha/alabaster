use calcite_data::{
    ChatParameter, ChatTypeData, ItemInstrument, JukeboxSong, SoundEvent, entry_id,
};

use crate::load::LoadedRegistry;
use crate::value::Value;

const SOUND_EVENTS: &str = "minecraft:sound_event";

fn values(registry: &LoadedRegistry) -> impl Iterator<Item = (&str, &Value)> {
    registry
        .entries
        .iter()
        .map(|entry| (entry.id.as_str(), &entry.value))
}

pub fn sound_event(value: &Value) -> SoundEvent {
    match value {
        Value::Inline(direct) => SoundEvent::Direct(
            direct.at(0).text().to_owned().leak(),
            direct.field(1).map(Value::float),
        ),
        other => SoundEvent::Registered(
            entry_id(SOUND_EVENTS, other.text())
                .expect("sound events are checked when they decode"),
        ),
    }
}

pub fn jukebox_songs(registry: &LoadedRegistry) -> Vec<JukeboxSong> {
    values(registry)
        .map(|(_, song)| JukeboxSong {
            length_in_seconds: song.at(2).float(),
            comparator_output: song.at(3).int(),
        })
        .collect()
}

pub fn instruments(registry: &LoadedRegistry) -> Vec<ItemInstrument> {
    values(registry)
        .map(|(_, instrument)| ItemInstrument {
            sound_event: sound_event(instrument.at(0)),
            use_duration: instrument.at(1).float(),
            range: instrument.at(2).float(),
            durability_damage: instrument.at(3).int(),
        })
        .collect()
}

fn parameter(value: &Value) -> ChatParameter {
    match value.text() {
        "sender" => ChatParameter::Sender,
        "target" => ChatParameter::Target,
        _ => ChatParameter::Content,
    }
}

pub fn chat_types(registry: &LoadedRegistry) -> Vec<ChatTypeData> {
    values(registry)
        .map(|(id, chat_type)| {
            let chat = chat_type.at(0);
            let parameters: Vec<ChatParameter> = chat.at(1).items().iter().map(parameter).collect();
            ChatTypeData {
                name: id.to_owned().leak(),
                translation_key: chat.at(0).text().to_owned().leak(),
                parameters: parameters.leak(),
                style: chat.at(2).nbt().clone(),
            }
        })
        .collect()
}
