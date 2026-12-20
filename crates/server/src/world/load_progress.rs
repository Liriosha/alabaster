use std::time::Instant;

use crate::log;

const PREPARE_SERVER_WEIGHT: i32 = 10;
const LOG_INTERVAL_MILLIS: u128 = 500;

#[derive(Default)]
pub struct LoadProgress {
    started: Option<Instant>,
    next_log: u128,
    total_weight: i32,
    finalized_weight: i32,
    segment_weight: i32,
    segment_fraction: f32,
}

impl LoadProgress {
    fn begin(&mut self) {
        self.started.get_or_insert_with(Instant::now);
    }

    pub fn start_global_spawn(&mut self) {
        self.begin();
        log::info("Selecting global world spawn...");
    }

    pub fn start_initial_chunks(&mut self, total: i32) {
        self.begin();
        self.total_weight = PREPARE_SERVER_WEIGHT + total;
        self.finalized_weight += PREPARE_SERVER_WEIGHT;
        self.segment_weight = total;
        self.segment_fraction = 0.0;
        log::info(&format!("Loading {total} persistent chunks..."));
    }

    pub fn update_initial_chunks(&mut self, ready: i32, total: i32) {
        self.segment_fraction = if total == 0 {
            0.0
        } else {
            ready as f32 / total as f32
        };
        let Some(started) = self.started else {
            return;
        };
        if started.elapsed().as_millis() > self.next_log {
            self.next_log += LOG_INTERVAL_MILLIS;
            let percent = (self.progress() * 100.0).floor() as i32;
            log::info(&format!("Preparing spawn area: {percent}%"));
        }
    }

    pub fn finish_initial_chunks(&mut self) {
        self.finalized_weight += self.segment_weight;
        self.segment_weight = 0;
        let elapsed = self
            .started
            .map_or(0, |started| started.elapsed().as_millis());
        log::info(&format!("Time elapsed: {elapsed} ms"));
    }

    fn progress(&self) -> f32 {
        if self.total_weight == 0 {
            return 0.0;
        }
        (self.finalized_weight as f32 + self.segment_fraction * self.segment_weight as f32)
            / self.total_weight as f32
    }
}
