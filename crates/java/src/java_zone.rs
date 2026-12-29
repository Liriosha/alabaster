use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, Offset, TimeZone};

use crate::time_zone;
use crate::zone_names::{self, ZoneRow};

const FIRST_TRANSITION_MILLIS: i64 = -2_208_988_800_000;
const HOUR_MILLIS: i64 = 3_600_000;
const REPEATING_FROM_MILLIS: i64 = 221_845_392_000_000;
const GREGORIAN_CYCLE_MILLIS: i64 = 146_097 * 86_400_000;

#[derive(Clone)]
pub(crate) struct JavaZone {
    pub row: Option<usize>,
    rules: TimeZone,
    raw_millis: i64,
    dst_millis: i64,
}

pub(crate) struct Offsets {
    pub raw: i64,
    pub dst: i64,
}

impl JavaZone {
    pub fn of_row(row: usize) -> Option<JavaZone> {
        let zone: &ZoneRow = zone_names::row(row)?;
        let rules = time_zone::zone(&zone.rules_id)
            .unwrap_or_else(|| TimeZone::fixed(offset(zone.raw_millis)));
        Some(JavaZone {
            row: Some(row),
            rules,
            raw_millis: zone.raw_millis,
            dst_millis: zone.dst_millis,
        })
    }

    pub fn of(rules: TimeZone) -> JavaZone {
        let row = rules.iana_name().and_then(zone_names::row_of_id);
        if let Some(zone) = row.and_then(JavaZone::of_row) {
            return zone;
        }
        let now = rules.to_offset_info(Timestamp::now());
        let total = i64::from(now.offset().seconds()) * 1000;
        let raw_millis = if now.dst().is_dst() {
            total - HOUR_MILLIS
        } else {
            total
        };
        JavaZone {
            row: None,
            rules,
            raw_millis,
            dst_millis: HOUR_MILLIS,
        }
    }

    pub fn rules_name(&self) -> String {
        self.rules.iana_name().unwrap_or_default().to_owned()
    }

    pub fn row(&self) -> Option<&'static ZoneRow> {
        zone_names::row(self.row?)
    }

    pub fn offsets_at(&self, instant: i64) -> Offsets {
        if instant < FIRST_TRANSITION_MILLIS {
            return self.standard();
        }
        let Ok(timestamp) = Timestamp::from_millisecond(repeating(instant)) else {
            return self.standard();
        };
        let info = self.rules.to_offset_info(timestamp);
        self.split(millis(info.offset()), info.dst().is_dst())
    }

    pub fn offsets_by_wall(&self, wall: i64) -> Offsets {
        if wall.wrapping_sub(self.raw_millis) < FIRST_TRANSITION_MILLIS {
            return self.standard();
        }
        let shifted = repeating(wall);
        let Some(civil) = civil_of(shifted) else {
            return self.standard();
        };
        let settled = match self.rules.to_ambiguous_timestamp(civil).offset() {
            AmbiguousOffset::Unambiguous { offset } => offset,
            AmbiguousOffset::Gap { after, .. } | AmbiguousOffset::Fold { after, .. } => after,
        };
        self.offsets_at(shifted - millis(settled))
    }

    fn standard(&self) -> Offsets {
        Offsets {
            raw: self.raw_millis,
            dst: 0,
        }
    }

    fn split(&self, total: i64, dst: bool) -> Offsets {
        if total == self.raw_millis {
            return self.standard();
        }
        if self.dst_millis != 0 && total == self.raw_millis + self.dst_millis {
            return Offsets {
                raw: self.raw_millis,
                dst: self.dst_millis,
            };
        }
        if !dst {
            return Offsets { raw: total, dst: 0 };
        }
        let saving = if self.dst_millis == 0 {
            HOUR_MILLIS
        } else {
            self.dst_millis
        };
        Offsets {
            raw: total - saving,
            dst: saving,
        }
    }
}

fn repeating(millis: i64) -> i64 {
    if millis < REPEATING_FROM_MILLIS {
        return millis;
    }
    REPEATING_FROM_MILLIS + (millis - REPEATING_FROM_MILLIS).rem_euclid(GREGORIAN_CYCLE_MILLIS)
}

fn civil_of(wall: i64) -> Option<DateTime> {
    Some(
        Timestamp::from_millisecond(wall)
            .ok()?
            .to_zoned_datetime(TimeZone::UTC)
            .datetime(),
    )
}

fn millis(offset: Offset) -> i64 {
    i64::from(offset.seconds()) * 1000
}

fn offset(millis: i64) -> Offset {
    Offset::from_seconds((millis / 1000) as i32).unwrap_or(Offset::UTC)
}
