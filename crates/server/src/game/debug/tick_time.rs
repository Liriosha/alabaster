use crate::clock::Moment;
use std::time::Duration;

const FULL_TICK: usize = 0;
const TICK_SERVER_METHOD: usize = 1;
const SCHEDULED_TASKS: usize = 2;
const IDLE: usize = 3;
const DIMENSIONS: usize = 4;
const TICK_TIME_TYPE: i32 = 0;

pub(in crate::game) struct TickTimeLogger {
    enabled: bool,
    sample: [i64; DIMENSIONS],
    last_tick: Moment,
    tasks_started: Moment,
    idle: Duration,
}

impl Default for TickTimeLogger {
    fn default() -> TickTimeLogger {
        let now = Moment::now();
        TickTimeLogger {
            enabled: false,
            sample: [0; DIMENSIONS],
            last_tick: now,
            tasks_started: now,
            idle: Duration::ZERO,
        }
    }
}

fn nanos(duration: Duration) -> i64 {
    i64::try_from(duration.as_nanos()).unwrap_or(i64::MAX)
}

impl TickTimeLogger {
    pub(in crate::game) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub(in crate::game) fn tick_method_ran(&mut self, started: Moment) {
        if self.enabled {
            self.sample[TICK_SERVER_METHOD] = nanos(started.elapsed());
        }
    }

    pub(in crate::game) fn start_tasks(&mut self) {
        if self.enabled {
            self.tasks_started = Moment::now();
            self.idle = Duration::ZERO;
        }
    }

    pub(in crate::game) fn idled(&mut self, since: Moment) {
        if self.enabled {
            self.idle += since.elapsed();
        }
    }

    pub(in crate::game) fn finish_tasks(&mut self) {
        if self.enabled {
            self.sample[SCHEDULED_TASKS] =
                nanos(self.tasks_started.elapsed().saturating_sub(self.idle));
            self.sample[IDLE] = nanos(self.idle);
        }
    }

    pub(in crate::game) fn full_tick(&mut self) -> Option<Vec<u8>> {
        let now = Moment::now();
        let packet = self.enabled.then(|| {
            self.sample[FULL_TICK] = nanos(now.duration_since(self.last_tick));
            let packet = calcite_protocol::play::debug_sample(&self.sample, TICK_TIME_TYPE);
            self.sample = [0; DIMENSIONS];
            packet
        });
        self.last_tick = now;
        packet
    }
}
