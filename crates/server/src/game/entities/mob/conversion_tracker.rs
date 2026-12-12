use calcite_nbt::{Compound, Tag};
use calcite_protocol::play::EntityValue;

use crate::game::entities::data::SynchedData;

const NOT_CONVERTING: i32 = -1;

pub struct TrackerRule {
    pub slot: u8,
    pub affliction_tag: &'static str,
    pub total_affliction: i32,
    pub conversion_tag: &'static str,
    pub total_conversion: i32,
}

pub struct ConversionTracker {
    pub rule: &'static TrackerRule,
    pub affliction_time: i32,
    pub conversion_time: i32,
}

impl ConversionTracker {
    pub fn new(rule: &'static TrackerRule) -> ConversionTracker {
        ConversionTracker {
            rule,
            affliction_time: 0,
            conversion_time: 0,
        }
    }

    pub fn converting(&self, data: &SynchedData) -> bool {
        data.boolean(self.rule.slot)
    }

    fn set_converting(&self, data: &mut SynchedData, converting: bool) {
        data.set(self.rule.slot, EntityValue::Bool(converting));
    }

    pub fn start_conversion(&mut self, data: &mut SynchedData, time: i32) {
        self.conversion_time = time;
        self.set_converting(data, true);
    }

    pub fn tick(&mut self, data: &mut SynchedData, afflicted: bool) -> bool {
        if !afflicted {
            self.affliction_time = NOT_CONVERTING;
            self.set_converting(data, false);
            return false;
        }
        if self.converting(data) {
            self.conversion_time -= 1;
            return self.conversion_time < 0;
        }
        self.affliction_time += 1;
        if self.affliction_time >= self.rule.total_affliction {
            self.start_conversion(data, self.rule.total_conversion);
        }
        false
    }

    pub fn save(&self, data: &SynchedData, afflicted: bool, put: &mut impl FnMut(&str, Tag)) {
        put(
            self.rule.conversion_tag,
            Tag::Int(if self.converting(data) {
                self.conversion_time
            } else {
                NOT_CONVERTING
            }),
        );
        put(
            self.rule.affliction_tag,
            Tag::Int(if afflicted {
                self.affliction_time
            } else {
                NOT_CONVERTING
            }),
        );
    }

    pub fn load(&mut self, tag: &Compound, data: &mut SynchedData) {
        self.affliction_time = tag.int(self.rule.affliction_tag).unwrap_or(0);
        match tag.int(self.rule.conversion_tag).unwrap_or(NOT_CONVERTING) {
            NOT_CONVERTING => self.set_converting(data, false),
            time => self.start_conversion(data, time),
        }
    }
}
