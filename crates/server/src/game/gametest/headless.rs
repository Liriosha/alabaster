use crate::clock::Moment;
use std::process;

use calcite_brigadier::StringReader;
use calcite_random::RandomSource;

use super::super::Game;
use super::super::play::respawn_data;
use super::grid::Grid;
use super::info::{GameTestInfo, InfoId, RetryOptions};
use super::registry::{ROTATIONS, TestInstanceDef, parse_selection, test_instances};
use super::reporter::Reporter;
use super::runner::{
    Batch, DEFAULT_TESTS_PER_ROW, MAX_TESTS_PER_BATCH, Runner, Spawner, batch_infos,
};
use crate::log;

const OVERWORLD: usize = 0;
const PROGRESS_REPORT_INTERVAL: i64 = 20;
const TEST_POSITION_RANGE: i32 = 14_999_992;
const START_Y: i32 = 4;
const VERIFY_COPIES: usize = 100;
const NO_TRACKER: i32 = -1;
const CRASHED: i32 = 1;
const NO_TESTS: i32 = -1;
const NOT_STARTED: char = ' ';
const ONGOING: char = '_';
const SUCCEEDED: char = '+';
const FAILED_OPTIONAL: char = 'x';
const FAILED_REQUIRED: char = 'X';
const STOPWATCH_UNITS: [(u128, &str); 7] = [
    (86_400_000_000_000, "d"),
    (3_600_000_000_000, "h"),
    (60_000_000_000, "min"),
    (1_000_000_000, "s"),
    (1_000_000, "ms"),
    (1_000, "\u{3bc}s"),
    (1, "ns"),
];
const SIGNIFICANT_DIGITS: i32 = 4;

pub struct HeadlessRun {
    pub selection: Option<String>,
    pub verify: bool,
    pub repeat_count: i32,
    pub reporter: Reporter,
}

pub struct Headless {
    pending: Option<HeadlessRun>,
    batches: Vec<Batch>,
    tracker: Option<Vec<InfoId>>,
    started: Moment,
}

fn compact_four_digits(value: f64) -> String {
    if value == 0.0 {
        return format!("{value:.*}", (SIGNIFICANT_DIGITS - 1) as usize);
    }
    let fixed = |exponent: i32| {
        format!(
            "{value:.*}",
            (SIGNIFICANT_DIGITS - 1 - exponent).max(0) as usize
        )
    };
    let exponent = value.abs().log10().floor() as i32;
    let text = fixed(exponent);
    if text
        .parse::<f64>()
        .is_ok_and(|rounded| rounded.abs() >= 10f64.powi(exponent + 1))
    {
        return fixed(exponent + 1);
    }
    text
}

fn stopwatch_text(nanos: u128) -> String {
    let (size, unit) = STOPWATCH_UNITS
        .iter()
        .find(|(size, _)| nanos >= *size)
        .unwrap_or(&STOPWATCH_UNITS[STOPWATCH_UNITS.len() - 1]);
    format!(
        "{} {unit}",
        compact_four_digits(nanos as f64 / *size as f64)
    )
}

impl Game {
    pub fn start_headless(&mut self, run: HeadlessRun) {
        self.game_tests.headless = Some(Headless {
            pending: Some(run),
            batches: Vec::new(),
            tracker: None,
            started: Moment::now(),
        });
    }

    pub(in crate::game) fn init_headless(&mut self) {
        let Some(run) = self
            .game_tests
            .headless
            .as_mut()
            .and_then(|headless| headless.pending.take())
        else {
            return;
        };
        self.game_tests.reporter = run.reporter;
        let batches =
            self.evaluate_tests_to_run(run.selection.as_deref(), run.verify, run.repeat_count);
        if let Some(headless) = self.game_tests.headless.as_mut() {
            headless.batches = batches;
        }
        log::info("Started game test server");
    }

    pub(in crate::game) fn is_headless(&self) -> bool {
        self.game_tests.headless.is_some()
    }

    fn test_level(&self, test: &TestInstanceDef) -> usize {
        self.shared
            .world
            .level_index(&test.dimension)
            .unwrap_or_else(|| {
                panic!(
                    "java.lang.IllegalStateException: Missing level for dimension: {}",
                    test.dimension
                )
            })
    }

    fn evaluate_tests_to_run(
        &mut self,
        selection: Option<&str>,
        verify: bool,
        repeat_count: i32,
    ) -> Vec<Batch> {
        let Some(selection) = selection else {
            let tests: Vec<TestInstanceDef> = test_instances()
                .iter()
                .filter(|test| !test.manual_only)
                .cloned()
                .collect();
            return self.batch_tests(tests, &[0], 1);
        };
        let (_, tests) = parse_selection(&mut StringReader::new(selection));
        let tests: Vec<TestInstanceDef> =
            tests.into_iter().filter(|test| !test.manual_only).collect();
        if tests.is_empty() {
            log::warn(&format!(
                "Test selection matcher ({selection}) found no tests"
            ));
            process::exit(NO_TESTS);
        }
        if verify {
            log::info(&format!(
                "Verify requested. Will run each test that matches {selection} {} times",
                VERIFY_COPIES * ROTATIONS.len()
            ));
            let rotations: Vec<usize> = (0..ROTATIONS.len()).collect();
            self.batch_tests(tests, &rotations, VERIFY_COPIES)
        } else if repeat_count > 0 {
            let total = (tests.len() as i32).wrapping_mul(repeat_count);
            log::info(&format!(
                "Each test that matches {selection} will be run {repeat_count} times (total: {total})"
            ));
            self.batch_tests(tests, &[0], repeat_count as usize)
        } else {
            log::info(&format!(
                "Will run tests matching {selection} ({} tests)",
                tests.len()
            ));
            self.batch_tests(tests, &[0], 1)
        }
    }

    fn batch_tests(
        &mut self,
        tests: Vec<TestInstanceDef>,
        rotations: &[usize],
        copies: usize,
    ) -> Vec<Batch> {
        let mut ids = Vec::new();
        for test in tests {
            let level = self.test_level(&test);
            for &rotation in rotations {
                for _ in 0..copies {
                    ids.push(self.game_tests.add(GameTestInfo::new(
                        test.clone(),
                        rotation,
                        level,
                        RetryOptions::NO_RETRIES,
                    )));
                }
            }
        }
        batch_infos(&mut self.game_tests, &ids, MAX_TESTS_PER_BATCH)
    }

    pub(in crate::game) fn tick_headless(&mut self) {
        let Some(headless) = &self.game_tests.headless else {
            return;
        };
        if headless.tracker.is_none() {
            self.start_headless_tests();
        }
        if self.shared.world.data.game_time % PROGRESS_REPORT_INTERVAL == 0 {
            log::info(&self.progress_bar());
        }
        let tracked = self.tracked_tests();
        if tracked.iter().all(|&id| self.game_tests.infos[id].done) {
            self.finish_headless_tests(&tracked);
        }
    }

    fn tracked_tests(&self) -> Vec<InfoId> {
        self.game_tests
            .headless
            .as_ref()
            .and_then(|headless| headless.tracker.clone())
            .unwrap_or_default()
    }

    fn start_headless_tests(&mut self) {
        let random = &mut self.shared.world.levels[OVERWORLD].random;
        let x = random.next_int_between_inclusive(-TEST_POSITION_RANGE, TEST_POSITION_RANGE);
        let z = random.next_int_between_inclusive(-TEST_POSITION_RANGE, TEST_POSITION_RANGE);
        let start = [x, START_Y, z];
        let dimension = self.shared.world.levels[OVERWORLD].name.clone();
        self.set_respawn_data(respawn_data(dimension, start, [0.0, 0.0]));
        let Some(headless) = self.game_tests.headless.as_mut() else {
            return;
        };
        let batches = std::mem::take(&mut headless.batches);
        let runner = Runner::new(
            batches,
            Spawner::InPlace,
            Spawner::Grid,
            Some(Grid::fixed(start, DEFAULT_TESTS_PER_ROW, false)),
        );
        let tracked = runner.all.clone();
        log::info(&format!(
            "{} tests are now running at position {x}, {START_Y}, {z}!",
            tracked.len()
        ));
        headless.tracker = Some(tracked);
        headless.started = Moment::now();
        self.install_runner(runner);
        self.start_runner();
    }

    fn progress_bar(&self) -> String {
        let mut bar = String::from('[');
        for id in self.tracked_tests() {
            let info = &self.game_tests.infos[id];
            bar.push(match &info.error {
                _ if !info.started => NOT_STARTED,
                None if info.done => SUCCEEDED,
                Some(_) if info.test.required => FAILED_REQUIRED,
                Some(_) => FAILED_OPTIONAL,
                None => ONGOING,
            });
        }
        bar.push(']');
        bar
    }

    fn failed_tests(&self, tracked: &[InfoId], required: bool) -> Vec<InfoId> {
        tracked
            .iter()
            .copied()
            .filter(|&id| {
                self.game_tests.infos[id].error.is_some()
                    && self.game_tests.infos[id].test.required == required
            })
            .collect()
    }

    fn finish_headless_tests(&mut self, tracked: &[InfoId]) {
        self.stopping = true;
        log::info(&self.progress_bar());
        self.finish_global_report();
        let elapsed = self
            .game_tests
            .headless
            .as_ref()
            .map_or(0, |headless| headless.started.elapsed().as_nanos());
        log::info(&format!(
            "========= {} GAME TESTS COMPLETE IN {} ======================",
            tracked.len(),
            stopwatch_text(elapsed)
        ));
        let failed_required = self.failed_tests(tracked, true);
        if failed_required.is_empty() {
            log::info(&format!("All {} required tests passed :)", tracked.len()));
        } else {
            log::info(&format!(
                "{} required tests failed :(",
                failed_required.len()
            ));
            self.log_failed_tests(&failed_required);
        }
        let failed_optional = self.failed_tests(tracked, false);
        if !failed_optional.is_empty() {
            log::info(&format!("{} optional tests failed", failed_optional.len()));
            self.log_failed_tests(&failed_optional);
        }
        log::info("====================================================");
    }

    fn log_failed_tests(&self, failed: &[InfoId]) {
        for &id in failed {
            let info = &self.game_tests.infos[id];
            let description = info
                .error
                .as_ref()
                .map(|error| calcite_protocol::plain_text(&error.description()))
                .unwrap_or_default();
            match info.rotation() {
                0 => log::info(&format!("   - {}: {description}", info.id())),
                rotation => log::info(&format!(
                    "   - {} with rotation {}: {description}",
                    info.id(),
                    ROTATIONS[rotation]
                )),
            }
        }
    }

    pub(in crate::game) fn exit_headless(&self) {
        let Some(headless) = &self.game_tests.headless else {
            return;
        };
        log::info("Game test server shutting down");
        let code = headless.tracker.as_ref().map_or(NO_TRACKER, |tracked| {
            self.failed_tests(tracked, true).len() as i32
        });
        process::exit(code);
    }

    pub(in crate::game) fn crash_headless(&self, report: &str) {
        if self.is_headless() {
            log::error(&format!("Game test server crashed\n{report}"));
            process::exit(CRASHED);
        }
    }
}
