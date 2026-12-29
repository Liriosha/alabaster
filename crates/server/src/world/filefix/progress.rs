use std::time::{Duration, Instant};

use calcite_java::float_to_string;
use calcite_java::json::JsonElement;

use crate::log;
use crate::log::MAIN_THREAD;
use crate::management::Notifier;

const LOG_INTERVAL: Duration = Duration::from_secs(1);
const PROGRESS_NOTIFICATION: &str = "world/upgrade_progress";

pub struct Progress {
    finished: usize,
    total: usize,
    last_logged: Option<Instant>,
    notifier: Notifier,
}

impl Progress {
    pub fn new(total: usize, notifier: Notifier) -> Progress {
        Progress {
            finished: 0,
            total,
            last_logged: None,
            notifier,
        }
    }

    pub fn add_operations(&mut self, count: usize) {
        self.total += count;
    }

    pub fn finish_operations(&mut self, count: usize) {
        self.finished += count;
        let now = Instant::now();
        if self
            .last_logged
            .is_some_and(|last| now < last + LOG_INTERVAL)
        {
            return;
        }
        self.last_logged = Some(now);
        let progress = self.finished as f32 / self.total as f32;
        log::info_from(
            MAIN_THREAD,
            &format!("Upgrading progress: {}%", (progress * 100.0) as i32),
        );
        self.notifier.notify(
            PROGRESS_NOTIFICATION,
            Some(JsonElement::Number(float_to_string(progress))),
        );
    }
}
