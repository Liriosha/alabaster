use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Counting,
    Failed,
    Finished,
    Upgrading,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Entities,
    Poi,
    Chunks,
}

pub struct State {
    pub status: Status,
    pub kind: Option<Kind>,
    pub total_chunks: usize,
    pub converted: usize,
    pub skipped: usize,
    pub finished: bool,
}

pub struct Progress(Mutex<State>);

impl Progress {
    pub fn new() -> Progress {
        Progress(Mutex::new(State {
            status: Status::Counting,
            kind: None,
            total_chunks: 0,
            converted: 0,
            skipped: 0,
            finished: false,
        }))
    }

    pub fn update(&self, change: impl FnOnce(&mut State)) {
        change(
            &mut self
                .0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );
    }

    pub fn read<T>(&self, view: impl FnOnce(&State) -> T) -> T {
        view(
            &self
                .0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    pub fn reset(&self, kind: Kind) {
        self.update(|state| {
            state.total_chunks = 0;
            state.converted = 0;
            state.skipped = 0;
            state.kind = Some(kind);
        });
    }

    pub fn count(&self, converted: bool) {
        self.update(|state| {
            if converted {
                state.converted += 1
            } else {
                state.skipped += 1
            }
        });
    }
}

pub fn status_key(state: &State) -> &'static str {
    match (state.status, state.kind) {
        (Status::Failed, _) => "optimizeWorld.stage.failed",
        (Status::Counting, _) | (_, None) => "optimizeWorld.stage.counting",
        (Status::Upgrading, Some(kind)) => upgrading_key(kind),
        (Status::Finished, Some(kind)) => finished_key(kind),
    }
}

fn upgrading_key(kind: Kind) -> &'static str {
    match kind {
        Kind::Entities => "optimizeWorld.stage.upgrading.entities",
        Kind::Poi => "optimizeWorld.stage.upgrading.poi",
        Kind::Chunks => "optimizeWorld.stage.upgrading.chunks",
    }
}

fn finished_key(kind: Kind) -> &'static str {
    match kind {
        Kind::Entities => "optimizeWorld.stage.finished.entities",
        Kind::Poi => "optimizeWorld.stage.finished.poi",
        Kind::Chunks => "optimizeWorld.stage.finished.chunks",
    }
}
