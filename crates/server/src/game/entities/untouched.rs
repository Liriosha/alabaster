use super::display::DisplayState;
use super::entity::{Behavior, Entity};

pub const CUSTOM_NAME_KEY: &str = "CustomName";
pub const CUSTOM_DATA_KEY: &str = "data";
pub const TAGS_KEY: &str = "Tags";
pub const ITEM_KEY: &str = "item";
pub const TRANSFORMATION_KEY: &str = "transformation";

const KEYS: [&str; 5] = [
    CUSTOM_NAME_KEY,
    CUSTOM_DATA_KEY,
    TAGS_KEY,
    ITEM_KEY,
    TRANSFORMATION_KEY,
];

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Untouched(u8);

impl Untouched {
    pub const NONE: Untouched = Untouched(0);

    pub fn beside(entity: &Entity, written: &str) -> Untouched {
        let held = [
            entity.name_settled && entity.custom_name.is_some(),
            entity
                .custom_compound()
                .is_some_and(|data| !data.is_empty()),
            !entity.tags.is_empty(),
            matches!(&entity.behavior, Behavior::Display(DisplayState::Item(held)) if held.reloads_in_place()),
            matches!(entity.behavior, Behavior::Display(_)),
        ];
        let mut bits = 0;
        for (index, (key, kept)) in KEYS.iter().zip(held).enumerate() {
            if kept && *key != written {
                bits |= 1 << index;
            }
        }
        Untouched(bits)
    }

    pub fn reloads_beside(self, entity: &Entity, written: &str) -> bool {
        let item_kept = match &entity.behavior {
            Behavior::Marker | Behavior::Display(DisplayState::Block) => true,
            Behavior::Display(DisplayState::Item(held)) => {
                written == ITEM_KEY || self.keeps(ITEM_KEY) || held.stack.is_empty()
            }
            _ => false,
        };
        let name_kept = entity.custom_name.is_none()
            || written == CUSTOM_NAME_KEY
            || self.keeps(CUSTOM_NAME_KEY);
        item_kept && name_kept && entity.vehicle.is_none() && entity.leash.is_none()
    }

    pub fn keeps(self, key: &str) -> bool {
        KEYS.iter()
            .position(|known| *known == key)
            .is_some_and(|index| self.0 & 1 << index != 0)
    }
}
