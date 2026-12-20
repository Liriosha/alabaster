use crate::clock::Moment;

use calcite_java::{OpenHashMap, double_to_string};

use super::profile_report::Sections;
use crate::log;

pub const SEPARATOR: char = '\u{1e}';
const ROOT: &str = "root";
const SLOW_SECTION_NANOS: u64 = 100_000_000;
const NANOS_PER_MILLISECOND: f64 = 1_000_000.0;
const PHASE_REPORT_TICKS: i32 = 200;

#[derive(Default)]
pub struct Section {
    pub duration: u64,
    pub max: u64,
    pub count: u64,
    pub counters: OpenHashMap<String, u64>,
}

pub struct Profiler {
    phases: Option<(Sections, i32)>,
    whole: Option<Sections>,
    single: Option<Sections>,
    path: String,
    stack: Vec<(usize, Moment)>,
}

impl Profiler {
    pub fn from_environment() -> Profiler {
        let phases = std::env::var_os("CALCITE_PHASES").map(|_| (Sections::new(0), 0));
        Profiler {
            phases,
            whole: None,
            single: None,
            path: String::new(),
            stack: Vec::new(),
        }
    }

    pub fn active(&self) -> bool {
        self.phases.is_some() || self.whole.is_some() || self.single.is_some()
    }

    pub fn record(&mut self, tick: i32) {
        self.whole = Some(Sections::new(tick));
        self.single = Some(Sections::new(tick));
    }

    pub fn next_single(&mut self, tick: i32) -> Option<Sections> {
        self.single.replace(Sections::new(tick))
    }

    pub fn finish(&mut self) -> Option<(Sections, Sections)> {
        Some((self.whole.take()?, self.single.take()?))
    }

    pub fn start_tick(&mut self) {
        if !self.active() {
            return;
        }
        self.path.clear();
        self.stack.clear();
        self.push(ROOT);
    }

    pub fn end_tick(&mut self) {
        if !self.active() {
            return;
        }
        self.pop();
        let Some((sections, ticks)) = &mut self.phases else {
            return;
        };
        *ticks += 1;
        if *ticks % PHASE_REPORT_TICKS == 0 {
            eprintln!("{}", sections.tree(*ticks));
            *sections = Sections::new(*ticks);
        }
    }

    pub fn push(&mut self, name: &str) {
        if !self.active() {
            return;
        }
        self.stack.push((self.path.len(), Moment::now()));
        if !self.path.is_empty() {
            self.path.push(SEPARATOR);
        }
        self.path.push_str(name);
    }

    pub fn push_with(&mut self, name: impl FnOnce() -> String) {
        if self.active() {
            self.push(&name());
        }
    }

    pub fn pop(&mut self) {
        let Some((parent, started)) = self.stack.pop() else {
            return;
        };
        let time = started.elapsed().as_nanos() as u64;
        for sections in sinks(&mut self.phases, &mut self.whole, &mut self.single) {
            let section = sections.entry(&self.path);
            section.duration += time;
            section.count += 1;
            section.max = section.max.max(time);
        }
        if self.whole.is_some() && time > SLOW_SECTION_NANOS {
            log::warn(&format!(
                "Something's taking too long! '{}' took approximately {} ms",
                self.path.replace(SEPARATOR, "."),
                double_to_string(time as f64 / NANOS_PER_MILLISECOND)
            ));
        }
        self.path.truncate(parent);
    }

    pub fn pop_push(&mut self, name: &str) {
        self.pop();
        self.push(name);
    }

    pub fn count(&mut self, counter: &str) {
        if !self.active() {
            return;
        }
        for sections in sinks(&mut self.phases, &mut self.whole, &mut self.single) {
            *sections
                .entry(&self.path)
                .counters
                .get_or_insert_with(counter.to_owned(), || 0) += 1;
        }
    }
}

fn sinks<'a>(
    phases: &'a mut Option<(Sections, i32)>,
    whole: &'a mut Option<Sections>,
    single: &'a mut Option<Sections>,
) -> impl Iterator<Item = &'a mut Sections> {
    phases
        .as_mut()
        .map(|(sections, _)| sections)
        .into_iter()
        .chain(whole.as_mut())
        .chain(single.as_mut())
}
