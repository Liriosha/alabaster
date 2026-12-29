use std::collections::VecDeque;
use std::sync::Arc;

use calcite_java::base64;
use calcite_protocol::play::{LastSeenUpdate, SIGNATURE_BYTES, last_seen_checksum};

pub type SignatureBytes = Arc<[u8; SIGNATURE_BYTES]>;

const WINDOW: usize = 20;
const CACHE_SIZE: usize = 128;
const IGNORED_CHECKSUM: i8 = 0;

pub fn same(left: &SignatureBytes, right: &SignatureBytes) -> bool {
    Arc::ptr_eq(left, right) || left == right
}

struct Tracked {
    signature: SignatureBytes,
    pending: bool,
}

pub struct LastSeenValidator {
    tracked: VecDeque<Option<Tracked>>,
    last_pending: Option<SignatureBytes>,
}

impl Default for LastSeenValidator {
    fn default() -> LastSeenValidator {
        LastSeenValidator {
            tracked: (0..WINDOW).map(|_| None).collect(),
            last_pending: None,
        }
    }
}

impl LastSeenValidator {
    pub fn add_pending(&mut self, signature: &SignatureBytes) {
        if self
            .last_pending
            .as_ref()
            .is_some_and(|last| same(last, signature))
        {
            return;
        }
        self.tracked.push_back(Some(Tracked {
            signature: Arc::clone(signature),
            pending: true,
        }));
        self.last_pending = Some(Arc::clone(signature));
    }

    pub fn tracked_count(&self) -> usize {
        self.tracked.len()
    }

    pub fn apply_offset(&mut self, offset: i32) -> Result<(), String> {
        let max_offset = self.tracked.len() - WINDOW;
        match usize::try_from(offset) {
            Ok(offset) if offset <= max_offset => {
                self.tracked.drain(..offset);
                Ok(())
            }
            _ => Err(format!(
                "Advanced last seen window by {offset} messages, but expected at most {max_offset}"
            )),
        }
    }

    pub fn apply_update(&mut self, update: &LastSeenUpdate) -> Result<Vec<SignatureBytes>, String> {
        self.apply_offset(update.offset)?;
        let length = (u32::BITS - update.acknowledged.leading_zeros()) as usize;
        if length > WINDOW {
            return Err(format!(
                "Last seen update contained {length} messages, but maximum window size is {WINDOW}"
            ));
        }
        let mut seen = Vec::new();
        for index in 0..WINDOW {
            let entry = &mut self.tracked[index];
            if update.acknowledged & (1 << index) != 0 {
                let Some(tracked) = entry else {
                    return Err(format!(
                        "Last seen update acknowledged unknown or previously ignored message at index {index}"
                    ));
                };
                tracked.pending = false;
                seen.push(Arc::clone(&tracked.signature));
            } else {
                if let Some(tracked) = entry.as_ref().filter(|tracked| !tracked.pending) {
                    return Err(format!(
                        "Last seen update ignored previously acknowledged message at index {index} and signature {}",
                        base64::encode(tracked.signature.as_slice())
                    ));
                }
                *entry = None;
            }
        }
        if update.checksum != IGNORED_CHECKSUM
            && update.checksum != last_seen_checksum(seen.iter().map(|signature| &**signature))
        {
            return Err(
                "Checksum mismatch on last seen update: the client and server must have desynced"
                    .to_owned(),
            );
        }
        Ok(seen)
    }
}

pub struct SignatureCache {
    entries: Vec<Option<SignatureBytes>>,
}

impl Default for SignatureCache {
    fn default() -> SignatureCache {
        SignatureCache {
            entries: vec![None; CACHE_SIZE],
        }
    }
}

impl SignatureCache {
    pub fn pack(&self, signature: &SignatureBytes) -> Option<i32> {
        self.entries
            .iter()
            .position(|entry| entry.as_ref().is_some_and(|entry| same(entry, signature)))
            .map(|index| index as i32)
    }

    pub fn push(&mut self, last_seen: &[SignatureBytes], signature: &SignatureBytes) {
        let mut queue: VecDeque<SignatureBytes> = last_seen.iter().cloned().collect();
        queue.push_back(Arc::clone(signature));
        let new_entries: Vec<SignatureBytes> = queue.iter().cloned().collect();
        let mut index = 0;
        while index < self.entries.len() {
            let Some(next) = queue.pop_back() else {
                break;
            };
            if let Some(old) = self.entries[index].replace(next)
                && !new_entries.iter().any(|entry| same(entry, &old))
            {
                queue.push_front(old);
            }
            index += 1;
        }
    }
}
