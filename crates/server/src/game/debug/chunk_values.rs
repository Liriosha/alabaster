use crate::outbox::Outbox;
use calcite_java::{JavaHash, JavaHashMap};
use calcite_protocol::play;

use crate::messages::Command;

const X_FACTOR: i32 = 1_664_525;
const HASH_OFFSET: i32 = 1_013_904_223;
const Z_MASK: i32 = -559_038_737;
const VEC_PRIME: i32 = 31;

pub(super) trait SourceKey: JavaHash + Copy + Eq {
    fn chunk(self) -> (i32, i32);
    fn packet(self, subscription: i32, value: Option<&[u8]>) -> Vec<u8>;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct ChunkKey(pub (i32, i32));

impl JavaHash for ChunkKey {
    fn java_hash(&self) -> i32 {
        let (x, z) = self.0;
        let x_part = X_FACTOR.wrapping_mul(x).wrapping_add(HASH_OFFSET);
        let z_part = X_FACTOR.wrapping_mul(z ^ Z_MASK).wrapping_add(HASH_OFFSET);
        x_part ^ z_part
    }
}

impl SourceKey for ChunkKey {
    fn chunk(self) -> (i32, i32) {
        self.0
    }

    fn packet(self, subscription: i32, value: Option<&[u8]>) -> Vec<u8> {
        play::debug_chunk_value(self.0, subscription, value)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct BlockKey(pub [i32; 3]);

impl JavaHash for BlockKey {
    fn java_hash(&self) -> i32 {
        let [x, y, z] = self.0;
        y.wrapping_add(z.wrapping_mul(VEC_PRIME))
            .wrapping_mul(VEC_PRIME)
            .wrapping_add(x)
    }
}

impl SourceKey for BlockKey {
    fn chunk(self) -> (i32, i32) {
        (self.0[0] >> 4, self.0[2] >> 4)
    }

    fn packet(self, subscription: i32, value: Option<&[u8]>) -> Vec<u8> {
        play::debug_block_value(self.0, subscription, value)
    }
}

pub(super) struct Tracker<'a> {
    pub uuid: u128,
    pub commands: &'a Outbox,
    pub tracks: &'a dyn Fn((i32, i32)) -> bool,
}

pub(super) struct Subscribers {
    subscription: i32,
    subscribed: Vec<u128>,
}

impl Subscribers {
    pub(super) fn new(subscription: i32) -> Subscribers {
        Subscribers {
            subscription,
            subscribed: Vec::new(),
        }
    }

    pub(super) fn subscription(&self) -> i32 {
        self.subscription
    }

    pub(super) fn has_any(&self) -> bool {
        !self.subscribed.is_empty()
    }

    pub(super) fn is_subscribed(&self, uuid: u128) -> bool {
        self.subscribed.contains(&uuid)
    }

    pub(super) fn follow(&mut self, uuid: u128, wanted: &[i32]) -> bool {
        let subscribed = wanted.contains(&self.subscription);
        if subscribed == self.is_subscribed(uuid) {
            return false;
        }
        if subscribed {
            self.subscribed.push(uuid);
        } else {
            self.subscribed.retain(|&known| known != uuid);
        }
        subscribed
    }

    pub(super) fn keep_present(&mut self, present: &[u128]) {
        self.subscribed.retain(|uuid| present.contains(uuid));
    }

    pub(super) fn send_to_tracking(
        &self,
        chunk: (i32, i32),
        packet: &[u8],
        trackers: &[Tracker<'_>],
    ) {
        for tracker in trackers
            .iter()
            .filter(|tracker| self.is_subscribed(tracker.uuid) && (tracker.tracks)(chunk))
        {
            let _ = tracker.commands.send(Command::Send(packet.to_vec()));
        }
    }
}

pub(super) struct Values<K: SourceKey> {
    pub(super) subscribers: Subscribers,
    sources: JavaHashMap<K, Option<Vec<u8>>>,
}

pub(super) type ChunkValues = Values<ChunkKey>;
pub(super) type BlockValues = Values<BlockKey>;

impl<K: SourceKey> Values<K> {
    pub(super) fn new(subscription: i32) -> Values<K> {
        Values {
            subscribers: Subscribers::new(subscription),
            sources: JavaHashMap::default(),
        }
    }

    pub(super) fn clear(&mut self) {
        self.sources.clear();
    }

    pub(super) fn register(&mut self, key: K) {
        self.sources.insert(key, None);
    }

    pub(super) fn holds(&self, key: K) -> bool {
        self.sources.get(&key).is_some()
    }

    pub(super) fn keys(&self) -> Vec<K> {
        self.sources.iter().map(|(key, _)| *key).collect()
    }

    pub(super) fn drop_chunk(&mut self, chunk: (i32, i32)) {
        for key in self.keys().into_iter().filter(|key| key.chunk() == chunk) {
            self.sources.remove(&key);
        }
    }

    pub(super) fn drop_source(&mut self, key: K, trackers: &[Tracker<'_>]) {
        if self.sources.remove(&key).is_none() {
            return;
        }
        let packet = key.packet(self.subscribers.subscription(), None);
        self.subscribers
            .send_to_tracking(key.chunk(), &packet, trackers);
    }

    pub(super) fn send_initial(&self, uuid: u128, chunk: (i32, i32), commands: &Outbox) {
        if !self.subscribers.is_subscribed(uuid) {
            return;
        }
        for (key, last) in self.sources.iter() {
            if let Some(last) = last
                && key.chunk() == chunk
            {
                let _ = commands.send(Command::Send(
                    key.packet(self.subscribers.subscription(), Some(last)),
                ));
            }
        }
    }

    pub(super) fn poll(&mut self, trackers: &[Tracker<'_>], value: &dyn Fn(K) -> Option<Vec<u8>>) {
        if !self.subscribers.has_any() {
            return;
        }
        for key in self.keys() {
            let now = value(key);
            let Some(last) = self.sources.get_mut(&key) else {
                continue;
            };
            if *last == now {
                continue;
            }
            *last = now;
            let packet = key.packet(self.subscribers.subscription(), last.as_deref());
            self.subscribers
                .send_to_tracking(key.chunk(), &packet, trackers);
        }
    }
}
