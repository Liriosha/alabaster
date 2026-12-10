use std::cell::{Cell, RefCell};

const CACHED: usize = 4;

type ChunkPos = (i32, i32);

#[derive(Default)]
pub struct ChunkReads {
    recent: Cell<[Option<(ChunkPos, bool)>; CACHED]>,
    newest: Cell<Option<ChunkPos>>,
    touched: RefCell<Vec<ChunkPos>>,
    recording: Cell<bool>,
    missed: Cell<Option<ChunkPos>>,
    attempted: RefCell<Vec<ChunkPos>>,
    muted: Cell<bool>,
    stale: Cell<bool>,
}

impl ChunkReads {
    pub fn touch(&self, pos: ChunkPos, below_full: impl FnOnce() -> bool) {
        if self.newest.get() == Some(pos) {
            return;
        }
        if self.cached(|entry| entry == (pos, true)) {
            self.newest.set(Some(pos));
        } else if self.store(pos, true) {
            self.touched.borrow_mut().push(pos);
            if below_full() {
                self.stale.set(true);
            }
        }
    }

    pub fn knows(&self, pos: ChunkPos) -> bool {
        self.newest.get() == Some(pos) || self.cached(|entry| entry == (pos, true))
    }

    pub fn take_stale(&self) -> bool {
        self.stale.replace(false)
    }

    pub fn take_touched(&self) -> Vec<ChunkPos> {
        std::mem::take(&mut self.touched.borrow_mut())
    }

    pub fn forget_recent(&self) {
        self.recent.set([None; CACHED]);
        self.newest.set(None);
    }

    pub fn peek(&self, pos: ChunkPos, present: bool) {
        if !self.cached(|(cached, _)| cached == pos) {
            self.store(pos, present);
        }
    }

    pub fn muted<T>(&self, read: impl FnOnce() -> T) -> T {
        let was = self.muted.replace(true);
        let value = read();
        self.muted.set(was);
        value
    }

    fn cached(&self, matches: impl Fn((ChunkPos, bool)) -> bool) -> bool {
        self.recent.get().into_iter().flatten().any(matches)
    }

    fn store(&self, pos: ChunkPos, present: bool) -> bool {
        if self.muted.get() {
            return false;
        }
        let mut recent = self.recent.get();
        recent.rotate_right(1);
        recent[0] = Some((pos, present));
        self.recent.set(recent);
        self.newest.set(present.then_some(pos));
        true
    }

    pub fn take(&self) -> Vec<ChunkPos> {
        self.forget_recent();
        self.stale.set(false);
        self.take_touched()
    }

    pub fn miss(&self, pos: ChunkPos) {
        if self.recording.get()
            && self.missed.get().is_none()
            && !self.attempted.borrow().contains(&pos)
        {
            self.missed.set(Some(pos));
        }
    }

    pub(super) fn record(&self) {
        self.recording.set(true);
        self.missed.set(None);
    }

    pub(super) fn first_miss(&self) -> Option<ChunkPos> {
        self.recording.set(false);
        let missed = self.missed.take();
        if let Some(pos) = missed {
            self.attempted.borrow_mut().push(pos);
        }
        missed
    }

    pub(super) fn forget_attempts(&self) {
        self.attempted.borrow_mut().clear();
    }
}
