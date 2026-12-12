use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::log;

pub const THREAD: &str = "Minecraft Services Discovery";

pub struct Fetched<T> {
    slot: Mutex<Slot<T>>,
    attempted: Condvar,
}

struct Slot<T> {
    attempted: bool,
    value: Option<Arc<T>>,
}

impl<T> Fetched<T> {
    pub fn new() -> Fetched<T> {
        Fetched {
            slot: Mutex::new(Slot {
                attempted: false,
                value: None,
            }),
            attempted: Condvar::new(),
        }
    }

    pub fn unavailable() -> Fetched<T> {
        Fetched {
            slot: Mutex::new(Slot {
                attempted: true,
                value: None,
            }),
            attempted: Condvar::new(),
        }
    }

    pub fn get(&self) -> Option<Arc<T>> {
        let mut slot = self.slot.lock().expect("fetch slots are never poisoned");
        while !slot.attempted {
            slot = self
                .attempted
                .wait(slot)
                .expect("fetch slots are never poisoned");
        }
        slot.value.clone()
    }

    fn finish(&self, value: Option<T>) -> bool {
        let mut slot = self.slot.lock().expect("fetch slots are never poisoned");
        if let Some(value) = value {
            slot.value = Some(Arc::new(value));
        }
        slot.attempted = true;
        self.attempted.notify_all();
        slot.value.is_some()
    }
}

pub struct Task {
    attempt: Box<dyn FnMut() -> bool + Send>,
    retry: Duration,
    refresh: Duration,
    failures: u32,
    due: Instant,
}

impl Task {
    pub fn new<T: Send + Sync + 'static>(
        fetched: Arc<Fetched<T>>,
        retry: Duration,
        refresh: Duration,
        mut fetch: impl FnMut() -> Result<Option<T>, String> + Send + 'static,
    ) -> Task {
        let attempt = move || {
            let value = match fetch() {
                Ok(value) => value,
                Err(exception) => {
                    log::warn_from(THREAD, &format!("Failed to connect\n{exception}"));
                    None
                }
            };
            fetched.finish(value)
        };
        Task {
            attempt: Box::new(attempt),
            retry,
            refresh,
            failures: 0,
            due: Instant::now(),
        }
    }
}

pub fn spawn(mut tasks: Vec<Task>, max_backoff: u32) -> std::io::Result<()> {
    thread::Builder::new()
        .name(THREAD.to_owned())
        .spawn(move || {
            loop {
                let Some(task) = tasks.iter_mut().min_by_key(|task| task.due) else {
                    return;
                };
                thread::sleep(task.due.saturating_duration_since(Instant::now()));
                let delay = if (task.attempt)() {
                    task.failures = 0;
                    task.refresh
                } else {
                    let exponent = task.failures.min(max_backoff);
                    task.failures += 1;
                    task.retry * (1 << exponent)
                };
                task.due = Instant::now() + delay;
            }
        })?;
    Ok(())
}
