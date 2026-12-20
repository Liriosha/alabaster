use crate::clock::Moment;
use std::rc::Rc;
use std::time::Duration;

use calcite_data::VERSION_ID;
use calcite_java::format_fixed;
use calcite_nbt::Tag;

use super::super::Game;
use super::super::metrics::Metrics;
use super::super::perf_report::{Deviation, Report, available_name, write_report};
use super::super::text::Text;
use super::message::{CommandError, failure};
use super::source::Source;
use super::{Ctx, Executor};
use crate::log;

const MAX_DURATION: Duration = Duration::from_secs(10);
const NANOS_PER_SECOND: f64 = 1_000_000_000.0;
const DECIMALS: usize = 2;

pub enum PerfRecorder {
    Pending(Source),
    Recording(Recording),
}

pub struct Recording {
    source: Source,
    started: Moment,
    ticks: i32,
    ending: bool,
    metrics: Metrics,
    deviations: Vec<Deviation>,
}

pub const EXECUTORS: &[(&str, Executor)] = &[("perf start", start), ("perf stop", stop)];

fn start(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    if matches!(game.perf, Some(PerfRecorder::Recording(_))) {
        return Err(failure("commands.perf.alreadyRunning", Vec::new()));
    }
    game.perf = Some(PerfRecorder::Pending(Rc::clone(&context.source)));
    game.send_success(
        &context.source,
        || Text::translatable("commands.perf.started", Vec::new()).into_tag(),
        false,
    );
    Ok(0)
}

fn stop(game: &mut Game, _: &Ctx) -> Result<i32, CommandError> {
    match &mut game.perf {
        Some(PerfRecorder::Recording(recording)) => {
            recording.ending = true;
            Ok(0)
        }
        _ => Err(failure("commands.perf.notRunning", Vec::new())),
    }
}

impl Game {
    pub(in crate::game) fn start_perf_tick(&mut self) {
        match &mut self.perf {
            Some(PerfRecorder::Pending(_)) => {
                let Some(PerfRecorder::Pending(source)) = self.perf.take() else {
                    return;
                };
                self.profiler.record(0);
                self.perf = Some(PerfRecorder::Recording(Recording {
                    source,
                    started: Moment::now(),
                    ticks: 1,
                    ending: false,
                    metrics: Metrics::start(self.shared.world.levels.len()),
                    deviations: Vec::new(),
                }));
            }
            Some(PerfRecorder::Recording(recording)) => {
                recording.ticks += 1;
                recording.metrics.start_tick();
            }
            None => {}
        }
    }

    pub(in crate::game) fn end_perf_tick(&mut self) {
        let Some(PerfRecorder::Recording(recording)) = &mut self.perf else {
            return;
        };
        let deviates = recording.metrics.end_tick(recording.ticks);
        let finished = recording.ending || recording.started.elapsed() > MAX_DURATION;
        let (single, whole) = if finished {
            match self.profiler.finish() {
                Some((whole, single)) => (Some(single), Some(whole)),
                None => (None, None),
            }
        } else {
            (self.profiler.next_single(recording.ticks), None)
        };
        if deviates && let Some(sections) = single {
            let nanos = sections.nanos();
            recording.deviations.push(Deviation {
                tick: recording.ticks,
                time: calcite_java::time_zone::now(),
                sections,
                nanos,
            });
        }
        if !finished {
            return;
        }
        let Some(PerfRecorder::Recording(Recording {
            source,
            started,
            ticks,
            metrics,
            deviations,
            ..
        })) = self.perf.take()
        else {
            return;
        };
        let seconds = started.elapsed().as_nanos() as f64 / NANOS_PER_SECOND;
        let arguments = vec![
            Tag::String(format_fixed(seconds, DECIMALS)),
            Tag::Int(ticks),
            Tag::String(format_fixed(f64::from(ticks) / seconds, DECIMALS)),
        ];
        self.send_success(
            &source,
            || Text::translatable("commands.perf.stopped", arguments).into_tag(),
            false,
        );
        let profile = whole.map(|sections| {
            let nanos = sections.nanos();
            (sections, nanos, ticks)
        });
        self.save_perf_report(
            &source,
            Report {
                metrics,
                deviations,
                profile,
                debug: self.debug_report(),
            },
        );
    }

    fn save_perf_report(&mut self, source: &Source, report: Report) {
        let stamp = crate::file_util::filename_date_time();
        let base = format!("{stamp}-{}-{VERSION_ID}", self.shared.world.data.level_name);
        let name = match available_name(&base) {
            Ok(name) => name,
            Err(error) => {
                self.send_failure(
                    source,
                    Text::translatable("commands.perf.reportFailed", Vec::new()).into_tag(),
                );
                log::error(&format!("Failed to create report name\n{error}"));
                return;
            }
        };
        if let Err(error) = write_report(&name, &self.system_report().lines(), &report) {
            log::error(&format!("Failed to save profiling report {name}\n{error}"));
            return;
        }
        let message =
            Text::translatable("commands.perf.reportSaved", vec![Tag::String(name)]).into_tag();
        self.send_success_from(log::IO_THREAD, source, &message);
    }
}
