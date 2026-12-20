use std::process;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use calcite_java::format_fixed;

use crate::crash_report::CrashReports;
use crate::log;
use crate::messages::{Event, EventSender};

const THREAD: &str = "Server Watchdog";
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(10);
const SHUTDOWN_POLL: Duration = Duration::from_millis(50);
const DESCRIPTION: &str = "Watching Server";
const EXCEPTION: &str = "java.lang.Error: Watchdog (Watching Server)";

pub struct TickClock {
    origin: Instant,
    next_tick: AtomicU64,
    millis_per_tick: AtomicU32,
    running: AtomicBool,
}

impl TickClock {
    pub fn new(millis_per_tick: f32) -> TickClock {
        TickClock {
            origin: Instant::now(),
            next_tick: AtomicU64::new(0),
            millis_per_tick: AtomicU32::new(millis_per_tick.to_bits()),
            running: AtomicBool::new(true),
        }
    }

    pub fn set_next_tick(&self, at: crate::clock::Moment, millis_per_tick: f32) {
        self.next_tick.store(
            at.real().saturating_duration_since(self.origin).as_nanos() as u64,
            Ordering::Relaxed,
        );
        self.millis_per_tick
            .store(millis_per_tick.to_bits(), Ordering::Relaxed);
    }

    pub fn stopped(&self) {
        self.running.store(false, Ordering::Relaxed);
    }

    fn overdue_nanos(&self) -> i64 {
        let now = self.origin.elapsed().as_nanos() as i64;
        now - self.next_tick.load(Ordering::Relaxed) as i64
    }
}

pub fn start(
    clock: Arc<TickClock>,
    max_tick_millis: i64,
    events: EventSender,
    reports: CrashReports,
) -> std::io::Result<()> {
    if max_tick_millis <= 0 {
        return Ok(());
    }
    let max_nanos = max_tick_millis.saturating_mul(1_000_000);
    let started = clock.origin.elapsed().as_nanos() as u64;
    clock.next_tick.fetch_max(started, Ordering::Relaxed);
    thread::Builder::new()
        .name(THREAD.to_owned())
        .spawn(move || watch(&clock, max_nanos, &events, &reports))
        .map(drop)
}

fn watch(clock: &TickClock, max_nanos: i64, events: &EventSender, reports: &CrashReports) {
    while clock.running.load(Ordering::Relaxed) {
        let overdue = clock.overdue_nanos();
        if overdue > max_nanos {
            crash(clock, overdue, events, reports);
        }
        thread::sleep(Duration::from_nanos((max_nanos - overdue).max(1) as u64));
    }
}

fn crash(clock: &TickClock, overdue: i64, events: &EventSender, reports: &CrashReports) -> ! {
    let should_be = f32::from_bits(clock.millis_per_tick.load(Ordering::Relaxed)) / 1000.0;
    let took = format_fixed(f64::from(overdue as f32 / 1.0e9), 2);
    let should_be = format_fixed(f64::from(should_be), 2);
    log::error_from(
        THREAD,
        &format!("A single server tick took {took} seconds (should be max {should_be})"),
    );
    log::error_from(
        THREAD,
        "Considering it to be crashed, server will forcibly shutdown.",
    );
    let report = reports.report(
        DESCRIPTION,
        EXCEPTION,
        None,
        &crate::system_report::SystemReport::new(),
    );
    println!("Crash report:\n{report}");
    reports.save(&report, THREAD);
    let _ = events.send(Event::Stop);
    let deadline = Instant::now() + SHUTDOWN_LIMIT;
    while clock.running.load(Ordering::Relaxed) && Instant::now() < deadline {
        thread::sleep(SHUTDOWN_POLL);
    }
    process::exit(1);
}
