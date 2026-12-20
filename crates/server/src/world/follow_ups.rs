use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

const BLOCK_TEXT: u8 = 1;
const RESHAPED: u8 = 2;

#[derive(Clone, Default)]
pub struct FollowUps(Arc<AtomicU8>);

impl FollowUps {
    pub fn note_block_text(&self) {
        self.0.fetch_or(BLOCK_TEXT, Ordering::Relaxed);
    }

    pub fn note_reshaped(&self) {
        self.0.fetch_or(RESHAPED, Ordering::Relaxed);
    }

    pub fn reshaped(&self) -> bool {
        self.0.load(Ordering::Relaxed) & RESHAPED != 0
    }

    pub fn take_block_text(&self) -> bool {
        self.take(BLOCK_TEXT)
    }

    pub fn take_reshaped(&self) -> bool {
        self.take(RESHAPED)
    }

    fn take(&self, bit: u8) -> bool {
        self.0.load(Ordering::Relaxed) & bit != 0
            && self.0.fetch_and(!bit, Ordering::Relaxed) & bit != 0
    }
}
