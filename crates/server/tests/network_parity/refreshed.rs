use calcite_data::entity_data_ids::LIVING_ENTITY_DATA_EFFECT_PARTICLES;
use calcite_data::packets::play::clientbound as play_out;
use calcite_protocol::Reader;

pub fn hides_effect(id: i32, packet: &[u8], refreshed: Option<i32>) -> bool {
    let Some(effect) = refreshed else {
        return false;
    };
    if id != play_out::UPDATE_MOB_EFFECT && id != play_out::REMOVE_MOB_EFFECT {
        return false;
    }
    let mut reader = Reader::new(packet);
    reader.varint().expect("packet id");
    reader.varint().expect("entity id");
    reader.varint().ok() == Some(effect)
}

pub fn without_particles(shown: String, refreshed: Option<i32>) -> Option<String> {
    if refreshed.is_none() {
        return Some(shown);
    }
    let prefix = format!("{LIVING_ENTITY_DATA_EFFECT_PARTICLES}=particles [");
    let Some(start) = shown.find(&prefix) else {
        return Some(shown);
    };
    let end = shown[start..]
        .find(']')
        .map_or(shown.len(), |offset| start + offset + 1);
    let kept = format!("{}{}", &shown[..start], &shown[end..]);
    let kept = kept
        .split(' ')
        .filter(|entry| !entry.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!kept.is_empty()).then_some(kept)
}
