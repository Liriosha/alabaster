use crate::clock::Moment;
use std::time::Duration;

use crate::log;

const OVERLOADED_THRESHOLD: Duration = Duration::from_secs(1);
const OVERLOADED_WARNING_INTERVAL: Duration = Duration::from_secs(10);
const THRESHOLD_TICKS: u64 = 20;
const WARNING_INTERVAL_TICKS: u64 = 100;
const NANOS_PER_MILLI: u128 = 1_000_000;

pub fn catch_up(next_tick: &mut Moment, last_warning: &mut Option<Moment>, tick_nanos: u64) {
    let behind = Moment::now().saturating_duration_since(*next_tick);
    let tick = Duration::from_nanos(tick_nanos);
    let warned_long_ago = last_warning.is_none_or(|last| {
        next_tick.saturating_duration_since(last)
            >= OVERLOADED_WARNING_INTERVAL + tick * WARNING_INTERVAL_TICKS as u32
    });
    if tick_nanos == 0
        || behind <= OVERLOADED_THRESHOLD + tick * THRESHOLD_TICKS as u32
        || !warned_long_ago
    {
        return;
    }
    let ticks = behind.as_nanos() / u128::from(tick_nanos);
    log::warn(&format!(
        "Can't keep up! Is the server overloaded? Running {}ms or {ticks} ticks behind",
        behind.as_nanos() / NANOS_PER_MILLI
    ));
    *next_tick += Duration::from_nanos((ticks * u128::from(tick_nanos)) as u64);
    *last_warning = Some(*next_tick);
}
