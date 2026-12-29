use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::thread::{self, JoinHandle};

use crate::log;

static THREAD_IDS: AtomicI32 = AtomicI32::new(0);

pub struct GenericThread {
    name: String,
    running: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl GenericThread {
    pub fn start(
        name: String,
        caller: &str,
        work: impl FnOnce(Arc<AtomicBool>) + Send + 'static,
    ) -> std::io::Result<GenericThread> {
        let running = Arc::new(AtomicBool::new(true));
        let thread_name = format!("{name} #{}", THREAD_IDS.fetch_add(1, Ordering::Relaxed) + 1);
        let flag = Arc::clone(&running);
        let handle = thread::Builder::new()
            .name(thread_name)
            .spawn(move || work(flag))?;
        log::info_from(caller, &format!("Thread {name} started"));
        Ok(GenericThread {
            name,
            running,
            handle: Some(handle),
        })
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn stop(&mut self, caller: &str) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
            log::info_from(caller, &format!("Thread {} stopped", self.name));
        }
    }
}

pub fn current_thread() -> String {
    thread::current().name().unwrap_or_default().to_owned()
}
