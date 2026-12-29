use super::super::Game;
use super::super::commands::Source;
use super::activation::Activation;
use super::environments::EnvironmentRef;
use super::grid::Grid;
use super::identity::hash_map_order;
use super::info::InfoId;
use super::ticker::GameTests;
use crate::log;

pub const DEFAULT_TESTS_PER_ROW: i32 = 8;
pub const MAX_TESTS_PER_BATCH: usize = 50;

#[derive(Clone, Debug)]
pub struct Batch {
    pub index: usize,
    pub infos: Vec<InfoId>,
    pub environment: EnvironmentRef,
    pub level: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spawner {
    InPlace,
    NotSet,
    Grid,
}

pub struct BatchTracker {
    pub index: usize,
    pub tests: Vec<InfoId>,
}

pub struct Summary {
    pub source: Source,
    pub tests: Vec<InfoId>,
    pub dimensions: Vec<usize>,
}

pub struct Runner {
    pub all: Vec<InfoId>,
    pub batches: Vec<Batch>,
    pub scheduled: Vec<InfoId>,
    pub batch_size: usize,
    pub stopped: bool,
    pub environment: Option<Activation>,
    pub existing: Spawner,
    pub new: Spawner,
    pub grid: Option<Grid>,
    pub halt_on_error: bool,
    pub clear_between_batches: bool,
    pub reports: Vec<(i32, i32)>,
    pub trackers: Vec<BatchTracker>,
    pub summary: Option<Summary>,
    pub batch_source: Option<Source>,
}

pub fn batch_infos(tests: &mut GameTests, ids: &[InfoId], size: usize) -> Vec<Batch> {
    let mut keys: Vec<(i32, (EnvironmentRef, usize, Vec<InfoId>))> = Vec::new();
    for &id in ids {
        let info = &tests.infos[id];
        match keys.iter_mut().find(|(_, (environment, level, _))| {
            *environment == info.test.environment && *level == info.level
        }) {
            Some((_, (_, _, grouped))) => grouped.push(id),
            None => {
                let (environment, level) = (info.test.environment.clone(), info.level);
                let hash = tests.identities.batch_key(&environment, level);
                keys.push((hash, (environment, level, vec![id])));
            }
        }
    }
    hash_map_order(keys)
        .into_iter()
        .flat_map(|(environment, level, grouped)| {
            grouped
                .chunks(size.max(1))
                .enumerate()
                .map(|(index, chunk)| Batch {
                    index,
                    infos: chunk.to_vec(),
                    environment: environment.clone(),
                    level,
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

impl Runner {
    pub fn new(batches: Vec<Batch>, existing: Spawner, new: Spawner, grid: Option<Grid>) -> Runner {
        let all = batches
            .iter()
            .flat_map(|batch| batch.infos.iter().copied())
            .collect();
        Runner {
            all,
            batches,
            scheduled: Vec::new(),
            batch_size: MAX_TESTS_PER_BATCH,
            stopped: true,
            environment: None,
            existing,
            new,
            grid,
            halt_on_error: false,
            clear_between_batches: false,
            reports: Vec::new(),
            trackers: Vec::new(),
            summary: None,
            batch_source: None,
        }
    }
}

impl Game {
    pub(in crate::game) fn runner(&mut self) -> Option<&mut Runner> {
        self.game_tests.runner.as_mut()
    }

    pub(in crate::game) fn install_runner(&mut self, mut runner: Runner) {
        if self.game_tests.runner.is_some() {
            log::error("The runner was already set in GameTestTicker");
        }
        for &id in &runner.all {
            self.game_tests.infos[id].report = runner.reports.len();
            runner.reports.push((0, 0));
        }
        self.game_tests.runner = Some(runner);
    }

    pub(in crate::game) fn start_runner(&mut self) {
        if let Some(runner) = self.runner() {
            runner.stopped = false;
        }
        self.run_batch(0);
    }

    pub(in crate::game) fn stop_runner(&mut self) {
        if let Some(runner) = self.runner() {
            runner.stopped = true;
        }
        self.end_current_environment();
    }

    pub(in crate::game) fn end_current_environment(&mut self) {
        if let Some(activation) = self.runner().and_then(|runner| runner.environment.take()) {
            self.teardown_environment(activation);
        }
    }

    pub(in crate::game) fn rerun_test(&mut self, id: InfoId) {
        let copy = self.game_tests.infos[id].copy_reset();
        let copy = self.game_tests.add(copy);
        let Some(runner) = self.runner() else {
            return;
        };
        if let Some(summary) = &mut runner.summary {
            summary.tests.push(copy);
        }
        runner.all.push(copy);
        runner.scheduled.push(copy);
        if runner.stopped {
            self.run_scheduled_reruns();
        }
    }

    pub(in crate::game) fn run_batch(&mut self, index: usize) {
        let Some(runner) = self.runner() else {
            return;
        };
        if index >= runner.batches.len() {
            self.end_current_environment();
            self.run_scheduled_reruns();
            return;
        }
        if index > 0 && runner.clear_between_batches {
            let previous = runner.batches[index - 1].infos.clone();
            for id in previous {
                self.clear_finished_test(id);
            }
        }
        let Some(runner) = self.runner() else {
            return;
        };
        let current = runner.batches[index].clone();
        self.grid_batch_start();
        let spawned: Vec<InfoId> = current
            .infos
            .iter()
            .filter_map(|&id| self.spawn_test(id))
            .collect();
        let environment = current.environment.registered_name().to_owned();
        log::info(&format!(
            "Running test environment '{environment}' batch {} ({} tests)...",
            current.index,
            spawned.len()
        ));
        self.end_current_environment();
        let activation = current
            .environment
            .definition()
            .map(|definition| self.activate_environment(&definition, current.level));
        let Some(runner) = self.runner() else {
            return;
        };
        runner.environment = activation;
        let source = runner.batch_source.clone();
        if let Some(source) = source {
            self.announce_batch(&source, &current);
        }
        let Some(runner) = self.runner() else {
            return;
        };
        let tracker = runner.trackers.len();
        runner.trackers.push(BatchTracker {
            index,
            tests: spawned.clone(),
        });
        for &id in &spawned {
            self.game_tests.infos[id].batch = Some(tracker);
        }
        self.game_tests.ticking.extend(spawned);
    }

    fn run_scheduled_reruns(&mut self) {
        let Some(runner) = self.game_tests.runner.as_mut() else {
            return;
        };
        if runner.scheduled.is_empty() {
            runner.batches.clear();
            runner.stopped = true;
            return;
        }
        let scheduled = std::mem::take(&mut runner.scheduled);
        let names: Vec<&str> = scheduled
            .iter()
            .map(|&id| self.game_tests.infos[id].id())
            .collect();
        log::info(&format!("Starting re-run of tests: {}", names.join(", ")));
        let batch_size = runner.batch_size;
        let batches = batch_infos(&mut self.game_tests, &scheduled, batch_size);
        let Some(runner) = self.game_tests.runner.as_mut() else {
            return;
        };
        runner.batches = batches;
        runner.stopped = false;
        self.run_batch(0);
    }

    fn spawn_test(&mut self, id: InfoId) -> Option<InfoId> {
        let runner = self.game_tests.runner.as_ref()?;
        let spawner = if self.game_tests.infos[id].block.is_none() {
            runner.new
        } else {
            runner.existing
        };
        match spawner {
            Spawner::NotSet => None,
            Spawner::InPlace => {
                self.prepare_test_structure(id).then_some(())?;
                self.game_tests.infos[id].start_execution(1);
                Some(id)
            }
            Spawner::Grid => self.grid_spawn(id),
        }
    }
}
