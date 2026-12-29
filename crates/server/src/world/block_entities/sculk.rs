use calcite_nbt::{Compound, Tag};

use super::super::game_events::Vibrations;

const LAST_FREQUENCY: &str = "last_vibration_frequency";
const LISTENER: &str = "listener";
const WARNING_LEVEL: &str = "warning_level";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SculkSensor {
    pub last_frequency: i32,
    pub vibrations: Vibrations,
}

impl SculkSensor {
    pub fn load(tag: &Compound) -> SculkSensor {
        SculkSensor {
            last_frequency: tag
                .get(LAST_FREQUENCY)
                .and_then(Tag::int_value)
                .unwrap_or(0),
            vibrations: Vibrations::load(tag.get(LISTENER)),
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        tag.insert(LAST_FREQUENCY.to_owned(), Tag::Int(self.last_frequency));
        tag.insert(LISTENER.to_owned(), self.vibrations.save());
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SculkShrieker {
    pub warning_level: i32,
    pub vibrations: Vibrations,
}

impl SculkShrieker {
    pub fn load(tag: &Compound) -> SculkShrieker {
        SculkShrieker {
            warning_level: tag.get(WARNING_LEVEL).and_then(Tag::int_value).unwrap_or(0),
            vibrations: Vibrations::load(tag.get(LISTENER)),
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        tag.insert(WARNING_LEVEL.to_owned(), Tag::Int(self.warning_level));
        tag.insert(LISTENER.to_owned(), self.vibrations.save());
    }
}
