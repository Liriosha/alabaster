use crate::clock::Moment;
use std::time::Duration;

use calcite_java::{double_to_string, hash_map_order_in, string_hash};

use crate::log;

const TICKING: &str = "ticking";
const CPU: &str = "cpu";
const TICK_TIME: &str = "ticktime";
const TICK_COLUMN: &str = "@tick";
const ROW_END: &str = "\r\n";
const CPU_POLL: Duration = Duration::from_millis(501);
const DEVIATION_RATIO: f64 = 2.0;
const PERCENT: f64 = 100.0;
const LOAD_FACTOR: f32 = 0.75;
const MIN_CAPACITY: usize = 16;
const OTHER_SAMPLERS: usize = 10;

pub struct Metrics {
    levels: usize,
    tick_started: Moment,
    previous_tick_time: Option<f64>,
    tick_times: Vec<(i32, f64)>,
    cpus: Option<CpuStats>,
    cpu_loads: Vec<(i32, Vec<f64>)>,
}

impl Metrics {
    pub fn start(levels: usize) -> Metrics {
        let cpus = CpuStats::new();
        if cpus.is_none() {
            log::warn("Failed to query cpu, no cpu stats will be recorded");
        }
        Metrics {
            levels,
            tick_started: Moment::now(),
            previous_tick_time: None,
            tick_times: Vec::new(),
            cpus,
            cpu_loads: Vec::new(),
        }
    }

    pub fn start_tick(&mut self) {
        self.tick_started = Moment::now();
    }

    pub fn end_tick(&mut self, tick: i32) -> bool {
        let tick_time = self.tick_started.elapsed().as_nanos() as f64;
        self.tick_times.push((tick, tick_time));
        if let Some(cpus) = &mut self.cpus {
            self.cpu_loads.push((tick, cpus.loads()));
        }
        let deviates = self.previous_tick_time.is_some_and(|previous| {
            tick_time > previous && (tick_time - previous) / previous >= DEVIATION_RATIO
        });
        self.previous_tick_time = Some(tick_time);
        deviates
    }

    pub fn files(&self) -> Vec<(String, String)> {
        let mut files = vec![(
            TICKING.to_owned(),
            csv(
                &[TICK_TIME.to_owned()],
                self.tick_times
                    .iter()
                    .map(|(tick, value)| (*tick, vec![*value])),
            ),
        )];
        if let Some(count) = self.cpu_loads.first().map(|(_, loads)| loads.len()) {
            let names: Vec<String> = (0..count).map(|index| format!("cpu#{index}")).collect();
            let order = sampler_order(&names, self.levels);
            let columns: Vec<String> = order.iter().map(|&index| names[index].clone()).collect();
            let rows = self
                .cpu_loads
                .iter()
                .map(|(tick, loads)| (*tick, order.iter().map(|&index| loads[index]).collect()));
            files.push((CPU.to_owned(), csv(&columns, rows)));
        }
        files
    }
}

fn sampler_order(names: &[String], levels: usize) -> Vec<usize> {
    let samplers = names.len() + OTHER_SAMPLERS + levels;
    let capacity = ((samplers as f32 / LOAD_FACTOR) as usize + 1)
        .max(MIN_CAPACITY)
        .next_power_of_two();
    let hashes: Vec<i32> = names.iter().map(|name| string_hash(name)).collect();
    hash_map_order_in(&hashes, capacity)
}

fn csv(columns: &[String], rows: impl Iterator<Item = (i32, Vec<f64>)>) -> String {
    let mut out = String::from(TICK_COLUMN);
    for column in columns {
        out.push(',');
        out.push_str(column);
    }
    out.push_str(ROW_END);
    for (tick, values) in rows {
        out.push_str(&tick.to_string());
        for value in values {
            out.push(',');
            out.push_str(&double_to_string(value));
        }
        out.push_str(ROW_END);
    }
    out
}

struct CpuStats {
    previous: Vec<Vec<u64>>,
    current: Vec<f64>,
    polled: Option<Moment>,
}

impl CpuStats {
    fn new() -> Option<CpuStats> {
        let previous = platform::cpu_ticks()?;
        let current = loads_between(&previous)?;
        Some(CpuStats {
            previous,
            current,
            polled: None,
        })
    }

    fn loads(&mut self) -> Vec<f64> {
        if self.polled.is_none_or(|polled| polled.elapsed() > CPU_POLL) {
            if let Some(current) = loads_between(&self.previous) {
                self.current = current;
            }
            if let Some(previous) = platform::cpu_ticks() {
                self.previous = previous;
            }
            self.polled = Some(Moment::now());
        }
        self.current.iter().map(|load| load * PERCENT).collect()
    }
}

fn loads_between(old: &[Vec<u64>]) -> Option<Vec<f64>> {
    let now = platform::cpu_ticks()?;
    Some(
        now.iter()
            .zip(old)
            .map(|(now, old)| {
                let total: i64 = now
                    .iter()
                    .zip(old)
                    .map(|(new, old)| *new as i64 - *old as i64)
                    .sum();
                let idle = platform::idle(now) as i64 - platform::idle(old) as i64;
                if total > 0 && idle >= 0 {
                    (total - idle) as f64 / total as f64
                } else {
                    0.0
                }
            })
            .collect(),
    )
}

#[cfg(target_os = "linux")]
mod platform {
    const STAT: &str = "/proc/stat";
    const TICK_TYPES: usize = 8;
    const IDLE: usize = 3;
    const IO_WAIT: usize = 4;

    pub fn cpu_ticks() -> Option<Vec<Vec<u64>>> {
        let stat = std::fs::read_to_string(STAT).ok()?;
        let cpus: Vec<Vec<u64>> = stat
            .lines()
            .filter(|line| {
                line.strip_prefix("cpu")
                    .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
            })
            .map(|line| {
                line.split_whitespace()
                    .skip(1)
                    .take(TICK_TYPES)
                    .filter_map(|value| value.parse().ok())
                    .collect()
            })
            .collect();
        (!cpus.is_empty()).then_some(cpus)
    }

    pub fn idle(ticks: &[u64]) -> u64 {
        ticks.get(IDLE).copied().unwrap_or(0) + ticks.get(IO_WAIT).copied().unwrap_or(0)
    }
}

#[cfg(not(target_os = "linux"))]
mod platform {
    pub fn cpu_ticks() -> Option<Vec<Vec<u64>>> {
        None
    }

    pub fn idle(_: &[u64]) -> u64 {
        0
    }
}
