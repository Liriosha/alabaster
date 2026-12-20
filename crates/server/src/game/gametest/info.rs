use crate::clock::Moment;

use calcite_nbt::Tag;

use super::registry::{ROTATIONS, TestInstanceDef};
use crate::game::text::Text;
use crate::world::block_entities::TestInstance;
use crate::world::blocks::Pos;

pub type InfoId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetryOptions {
    pub tries: i32,
    pub halt_on_failure: bool,
}

impl RetryOptions {
    pub const NO_RETRIES: RetryOptions = RetryOptions {
        tries: 1,
        halt_on_failure: true,
    };

    pub fn unlimited(&self) -> bool {
        self.tries < 1
    }

    pub fn has_tries_left(&self, attempts: i32, successes: i32) -> bool {
        let has_failures = attempts != successes;
        let has_more_attempts = self.unlimited() || attempts < self.tries;
        has_more_attempts && (!has_failures || !self.halt_on_failure)
    }

    pub fn has_retries(&self) -> bool {
        self.tries != 1
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum TestError {
    Assert {
        message: Tag,
        tick: i32,
    },
    AssertPos {
        message: Tag,
        absolute: Pos,
        relative: Pos,
        tick: i32,
    },
    Timeout(Tag),
    Unknown(String),
}

impl TestError {
    pub fn description(&self) -> Tag {
        match self {
            TestError::Assert { message, tick } => {
                Text::translatable("test.error.tick", vec![message.clone(), Tag::Int(*tick)])
                    .into_tag()
            }
            TestError::AssertPos {
                message,
                absolute,
                relative,
                tick,
            } => {
                let mut args = vec![message.clone()];
                args.extend(
                    absolute
                        .iter()
                        .chain(relative.iter())
                        .map(|value| Tag::Int(*value)),
                );
                args.push(Tag::Int(*tick));
                Text::translatable("test.error.position", args).into_tag()
            }
            TestError::Timeout(message) => message.clone(),
            TestError::Unknown(reason) => {
                Text::translatable("test.error.unknown", vec![Tag::String(reason.clone())])
                    .into_tag()
            }
        }
    }

    pub fn message(&self) -> String {
        match self {
            TestError::Unknown(reason) => reason.clone(),
            other => calcite_protocol::plain_text(&other.description()),
        }
    }

    pub fn is_assert(&self) -> bool {
        matches!(self, TestError::Assert { .. } | TestError::AssertPos { .. })
    }
}

pub struct GameTestInfo {
    pub test: TestInstanceDef,
    pub level: usize,
    pub block: Option<Pos>,
    pub extra_rotation: usize,
    pub retry: RetryOptions,
    pub report: usize,
    pub batch: Option<usize>,
    pub placed: bool,
    pub chunks_loaded: bool,
    pub tick: i32,
    pub started: bool,
    pub done: bool,
    pub error: Option<TestError>,
    pub each_tick: Option<(i32, i32)>,
    pub kept: Option<(u64, TestInstance)>,
    started_at: Option<Moment>,
    run_time: u128,
}

impl GameTestInfo {
    pub fn new(
        test: TestInstanceDef,
        extra_rotation: usize,
        level: usize,
        retry: RetryOptions,
    ) -> GameTestInfo {
        GameTestInfo {
            test,
            level,
            block: None,
            extra_rotation,
            retry,
            report: 0,
            batch: None,
            placed: false,
            chunks_loaded: false,
            tick: 0,
            started: false,
            done: false,
            error: None,
            each_tick: None,
            kept: None,
            started_at: None,
            run_time: 0,
        }
    }

    pub fn copy_reset(&self) -> GameTestInfo {
        let mut copy = GameTestInfo::new(
            self.test.clone(),
            self.extra_rotation,
            self.level,
            self.retry,
        );
        copy.block = self.block;
        copy.report = self.report;
        copy
    }

    pub fn id(&self) -> &str {
        &self.test.id
    }

    pub fn rotation(&self) -> usize {
        (self.test.rotation + self.extra_rotation) % ROTATIONS.len()
    }

    pub fn start_execution(&mut self, delay: i32) {
        self.tick = -(self.test.setup_ticks + delay + 1);
    }

    pub fn start_timer(&mut self) {
        self.started_at = Some(Moment::now());
    }

    pub fn finish(&mut self) {
        if self.done {
            return;
        }
        self.done = true;
        if let Some(started) = self.started_at.take() {
            self.run_time = started.elapsed().as_millis();
        }
    }

    pub fn run_time(&self) -> u128 {
        self.started_at
            .map_or(self.run_time, |started| started.elapsed().as_millis())
    }

    pub fn fail_with(&mut self, message: Tag) {
        self.error = Some(TestError::Assert {
            message,
            tick: self.tick,
        });
    }

    pub fn is_flaky(&self) -> bool {
        self.test.max_attempts > 1
    }
}
