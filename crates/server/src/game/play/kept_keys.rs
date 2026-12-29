use calcite_nbt::{Compound, Tag};
use calcite_world::Spawn;

use crate::game::component::{self, Decoding};

const CUSTOM_NAME: &str = "CustomName";
const CUSTOM_DATA: &str = "data";
const RESPAWN: &str = "respawn";
const FORCED: &str = "forced";
const SHOULDERS: [&str; 2] = ["ShoulderEntityLeft", "ShoulderEntityRight"];
const SET_FLAGS: [&str; 4] = ["CustomNameVisible", "Silent", "Glowing", "HasVisualFire"];

pub fn clean(mut kept: Compound) -> Compound {
    let name = kept.remove(CUSTOM_NAME).and_then(|name| {
        component::decode(&Decoding::new(), &name)
            .into_result()
            .ok()
    });
    if let Some(name) = name {
        kept.insert(CUSTOM_NAME.to_owned(), component::encode(&name));
    }
    for flag in SET_FLAGS {
        let set = kept.boolean(flag).unwrap_or(false);
        kept.remove(flag);
        if set {
            kept.insert(flag.to_owned(), Tag::Byte(1));
        }
    }
    if !matches!(kept.get(CUSTOM_DATA), Some(Tag::Compound(data)) if !data.is_empty()) {
        kept.remove(CUSTOM_DATA);
    }
    if let Some(respawn) = kept
        .remove(RESPAWN)
        .and_then(|respawn| respawn_again(&respawn))
    {
        kept.insert(RESPAWN.to_owned(), Tag::Compound(respawn));
    }
    for shoulder in SHOULDERS {
        if !matches!(kept.get(shoulder), Some(Tag::Compound(entity)) if !entity.is_empty()) {
            kept.remove(shoulder);
        }
    }
    kept
}

fn respawn_again(respawn: &Tag) -> Option<Compound> {
    let Tag::Compound(respawn) = respawn else {
        return None;
    };
    let forced = match respawn.get(FORCED) {
        Some(_) => respawn.boolean(FORCED)?,
        None => false,
    };
    let mut again = Spawn::from_nbt(respawn)?.to_nbt();
    if forced {
        again.insert(FORCED.to_owned(), Tag::Byte(1));
    }
    Some(again)
}
