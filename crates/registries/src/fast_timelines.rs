use calcite_data::{TimeMarkerData, TimelineData};

use crate::fast_environment::tracks;

use crate::load::LoadedRegistry;
use crate::value::Value;

fn markers(timeline: &Value) -> &'static [TimeMarkerData] {
    let Value::Map(entries) = timeline.at(3) else {
        return &[];
    };
    let markers: Vec<TimeMarkerData> = entries
        .iter()
        .map(|(name, info)| TimeMarkerData {
            name: name.text().to_owned().leak(),
            ticks: info.at(0).int(),
            show_in_commands: info.at(1).boolean(),
        })
        .collect();
    markers.leak()
}

pub fn timelines(registry: &LoadedRegistry) -> Vec<TimelineData> {
    let leaked = |value: &Value| -> &'static str { value.text().to_owned().leak() };
    registry
        .entries
        .iter()
        .map(|entry| {
            let timeline = &entry.value;
            TimelineData {
                name: entry.id.clone().leak(),
                clock: leaked(timeline.at(0)),
                period_ticks: timeline.field(1).map(Value::int),
                time_markers: markers(timeline),
                tracks: tracks(timeline.at(2)),
            }
        })
        .collect()
}
