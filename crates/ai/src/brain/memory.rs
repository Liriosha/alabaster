use std::marker::PhantomData;

use super::kinds::MemoryKind;

const NEVER_EXPIRE: i64 = i64::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryStatus {
    ValuePresent,
    ValueAbsent,
    Registered,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GlobalPos {
    pub dimension: String,
    pub pos: [i32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PositionTracker {
    Block([i32; 3]),
    Point([f64; 3]),
    Entity {
        id: i32,
        track_eye_height: bool,
        target_eye_height: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hurt {
    pub damage_type: u32,
    pub attacker: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct VisibleEntities {
    pub nearby: Vec<i32>,
    tested: Vec<(i32, bool)>,
}

impl VisibleEntities {
    pub fn new(nearby: Vec<i32>) -> VisibleEntities {
        VisibleEntities {
            nearby,
            tested: Vec::new(),
        }
    }

    pub fn tested(&self, id: i32) -> Option<bool> {
        self.tested
            .iter()
            .find(|(known, _)| *known == id)
            .map(|(_, visible)| *visible)
    }

    pub fn remember(&mut self, id: i32, visible: bool) {
        if self.tested(id).is_none() {
            self.tested.push((id, visible));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WalkTarget {
    pub target: PositionTracker,
    pub speed: f32,
    pub close_enough: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntityRef(pub i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpearStatus {
    Approach,
    Charging,
    Retreat,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Entities(pub Vec<i32>);

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Positions(pub Vec<GlobalPos>);

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Uuids(pub Vec<u128>);

#[derive(Clone, Debug, PartialEq)]
pub enum MemoryValue {
    Unit,
    Bool(bool),
    Int(i32),
    Long(i64),
    Block([i32; 3]),
    Point([f64; 3]),
    Global(GlobalPos),
    Globals(Positions),
    Entity(EntityRef),
    Entities(Entities),
    Uuid(u128),
    Uuids(Uuids),
    Walk(WalkTarget),
    Look(PositionTracker),
    Hurt(Hurt),
    Visible(VisibleEntities),
    Spear(SpearStatus),
}

impl PositionTracker {
    pub fn entity(&self) -> Option<i32> {
        match self {
            PositionTracker::Entity { id, .. } => Some(*id),
            PositionTracker::Block(_) | PositionTracker::Point(_) => None,
        }
    }

    fn entities(&self) -> &[i32] {
        match self {
            PositionTracker::Entity { id, .. } => std::slice::from_ref(id),
            PositionTracker::Block(_) | PositionTracker::Point(_) => &[],
        }
    }
}

impl MemoryValue {
    pub fn entities(&self) -> &[i32] {
        match self {
            MemoryValue::Entity(EntityRef(id)) => std::slice::from_ref(id),
            MemoryValue::Entities(Entities(ids)) => ids,
            MemoryValue::Visible(visible) => &visible.nearby,
            MemoryValue::Walk(walk) => walk.target.entities(),
            MemoryValue::Look(tracker) => tracker.entities(),
            MemoryValue::Hurt(hurt) => hurt.attacker.as_slice(),
            _ => &[],
        }
    }
}

pub trait MemoryType: Sized {
    fn wrap(self) -> MemoryValue;

    fn peek(value: &MemoryValue) -> Option<&Self>;

    fn peek_mut(value: &mut MemoryValue) -> Option<&mut Self>;

    fn empty_collection(&self) -> bool {
        false
    }
}

macro_rules! memory_type {
    ($type:ty, $variant:ident) => {
        impl MemoryType for $type {
            fn wrap(self) -> MemoryValue {
                MemoryValue::$variant(self)
            }

            fn peek(value: &MemoryValue) -> Option<&$type> {
                match value {
                    MemoryValue::$variant(inner) => Some(inner),
                    _ => None,
                }
            }

            fn peek_mut(value: &mut MemoryValue) -> Option<&mut $type> {
                match value {
                    MemoryValue::$variant(inner) => Some(inner),
                    _ => None,
                }
            }
        }
    };
    ($type:ty, $variant:ident, collection) => {
        impl MemoryType for $type {
            fn wrap(self) -> MemoryValue {
                MemoryValue::$variant(self)
            }

            fn peek(value: &MemoryValue) -> Option<&$type> {
                match value {
                    MemoryValue::$variant(inner) => Some(inner),
                    _ => None,
                }
            }

            fn peek_mut(value: &mut MemoryValue) -> Option<&mut $type> {
                match value {
                    MemoryValue::$variant(inner) => Some(inner),
                    _ => None,
                }
            }

            fn empty_collection(&self) -> bool {
                self.0.is_empty()
            }
        }
    };
}

memory_type!(bool, Bool);
memory_type!(i32, Int);
memory_type!(i64, Long);
memory_type!([i32; 3], Block);
memory_type!([f64; 3], Point);
memory_type!(GlobalPos, Global);
memory_type!(Positions, Globals, collection);
memory_type!(EntityRef, Entity);
memory_type!(Entities, Entities, collection);
memory_type!(u128, Uuid);
memory_type!(Uuids, Uuids, collection);
memory_type!(WalkTarget, Walk);
memory_type!(PositionTracker, Look);
memory_type!(Hurt, Hurt);
memory_type!(VisibleEntities, Visible);
memory_type!(SpearStatus, Spear);

impl MemoryType for () {
    fn wrap(self) -> MemoryValue {
        MemoryValue::Unit
    }

    fn peek(value: &MemoryValue) -> Option<&()> {
        match value {
            MemoryValue::Unit => Some(&()),
            _ => None,
        }
    }

    fn peek_mut(value: &mut MemoryValue) -> Option<&mut ()> {
        match value {
            MemoryValue::Unit => Some(Box::leak(Box::new(()))),
            _ => None,
        }
    }
}

pub struct Memory<T> {
    pub kind: MemoryKind,
    value: PhantomData<fn() -> T>,
}

impl<T> Clone for Memory<T> {
    fn clone(&self) -> Memory<T> {
        *self
    }
}

impl<T> Copy for Memory<T> {}

impl<T> Memory<T> {
    pub const fn of(kind: MemoryKind) -> Memory<T> {
        Memory {
            kind,
            value: PhantomData,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PackedMemory {
    pub kind: MemoryKind,
    pub value: MemoryValue,
    pub time_to_live: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
struct Slot {
    value: Option<MemoryValue>,
    time_to_live: i64,
}

impl Slot {
    fn clear(&mut self) {
        self.value = None;
        self.time_to_live = NEVER_EXPIRE;
    }

    fn tick(&mut self) {
        if self.value.is_some() && self.time_to_live != NEVER_EXPIRE {
            if self.time_to_live <= 0 {
                self.clear();
            } else {
                self.time_to_live -= 1;
            }
        }
    }
}

const _: () = assert!(MemoryKind::COUNT <= 1 << u8::BITS);

#[derive(Clone, Debug, PartialEq)]
pub struct Memories {
    slots: Vec<Option<Slot>>,
    registered: Vec<u8>,
}

impl Default for Memories {
    fn default() -> Memories {
        Memories {
            slots: vec![None; MemoryKind::COUNT],
            registered: Vec::new(),
        }
    }
}

impl Memories {
    pub fn register(&mut self, kind: MemoryKind) {
        let slot = &mut self.slots[kind as usize];
        if slot.is_some() {
            return;
        }
        *slot = Some(Slot {
            value: None,
            time_to_live: NEVER_EXPIRE,
        });
        let index = kind as u8;
        let at = self
            .registered
            .binary_search(&index)
            .unwrap_or_else(|at| at);
        self.registered.insert(at, index);
    }

    fn each_registered_mut(&mut self, apply: impl Fn(&mut Slot)) {
        for &index in &self.registered {
            if let Some(slot) = &mut self.slots[usize::from(index)] {
                apply(slot);
            }
        }
    }

    fn registered_slots(&self) -> impl Iterator<Item = (MemoryKind, &Slot)> {
        self.registered.iter().filter_map(|&index| {
            Some((
                MemoryKind::ALL[usize::from(index)],
                self.slots[usize::from(index)].as_ref()?,
            ))
        })
    }

    pub fn is_registered(&self, kind: MemoryKind) -> bool {
        self.slots[kind as usize].is_some()
    }

    pub fn is_empty(&self) -> bool {
        self.registered.is_empty()
    }

    pub fn has(&self, kind: MemoryKind) -> bool {
        self.check(kind, MemoryStatus::ValuePresent)
    }

    pub fn check(&self, kind: MemoryKind, status: MemoryStatus) -> bool {
        self.slots[kind as usize]
            .as_ref()
            .is_some_and(|slot| match status {
                MemoryStatus::Registered => true,
                MemoryStatus::ValuePresent => slot.value.is_some(),
                MemoryStatus::ValueAbsent => slot.value.is_none(),
            })
    }

    pub fn get<T: MemoryType>(&self, memory: Memory<T>) -> Option<&T> {
        let slot = self.slots[memory.kind as usize].as_ref()?;
        slot.value.as_ref().and_then(T::peek)
    }

    pub fn get_mut<T: MemoryType>(&mut self, memory: Memory<T>) -> Option<&mut T> {
        let slot = self.slots[memory.kind as usize].as_mut()?;
        slot.value.as_mut().and_then(T::peek_mut)
    }

    pub fn get_copy<T: MemoryType + Copy>(&self, memory: Memory<T>) -> Option<T> {
        self.get(memory).copied()
    }

    pub fn is_value<T: MemoryType + PartialEq>(&self, memory: Memory<T>, value: &T) -> bool {
        self.get(memory).is_some_and(|held| held == value)
    }

    pub fn time_until_expiry(&self, kind: MemoryKind) -> i64 {
        self.slots[kind as usize]
            .as_ref()
            .map_or(NEVER_EXPIRE, |slot| slot.time_to_live)
    }

    pub fn set<T: MemoryType>(&mut self, memory: Memory<T>, value: T) {
        self.set_with_expiry(memory, value, NEVER_EXPIRE);
    }

    pub fn set_or_erase<T: MemoryType>(&mut self, memory: Memory<T>, value: Option<T>) {
        match value {
            Some(value) => self.set(memory, value),
            None => self.erase(memory.kind),
        }
    }

    pub fn set_with_expiry<T: MemoryType>(
        &mut self,
        memory: Memory<T>,
        value: T,
        time_to_live: i64,
    ) {
        let Some(slot) = self.slots[memory.kind as usize].as_mut() else {
            return;
        };
        if value.empty_collection() {
            slot.clear();
        } else {
            slot.value = Some(value.wrap());
            slot.time_to_live = time_to_live;
        }
    }

    pub fn restore(&mut self, memory: PackedMemory) {
        if let Some(slot) = self.slots[memory.kind as usize].as_mut() {
            slot.value = Some(memory.value);
            slot.time_to_live = memory.time_to_live.unwrap_or(NEVER_EXPIRE);
        }
    }

    pub fn pack(&self) -> Vec<PackedMemory> {
        self.values()
            .filter(|(kind, _, _)| kind.codec().is_some())
            .map(|(kind, value, time_to_live)| PackedMemory {
                kind,
                value: value.clone(),
                time_to_live,
            })
            .collect()
    }

    pub fn erase(&mut self, kind: MemoryKind) {
        if let Some(slot) = self.slots[kind as usize].as_mut() {
            slot.clear();
        }
    }

    pub fn clear(&mut self) {
        self.each_registered_mut(Slot::clear);
    }

    pub fn forget_outdated(&mut self) {
        self.each_registered_mut(Slot::tick);
    }

    pub fn registered(
        &self,
    ) -> impl Iterator<Item = (MemoryKind, Option<(&MemoryValue, Option<i64>)>)> {
        self.registered_slots().map(|(kind, slot)| {
            let time_to_live = (slot.time_to_live != NEVER_EXPIRE).then_some(slot.time_to_live);
            (kind, slot.value.as_ref().map(|value| (value, time_to_live)))
        })
    }

    pub fn values(&self) -> impl Iterator<Item = (MemoryKind, &MemoryValue, Option<i64>)> {
        self.registered_slots().filter_map(|(kind, slot)| {
            let value = slot.value.as_ref()?;
            let time_to_live = (slot.time_to_live != NEVER_EXPIRE).then_some(slot.time_to_live);
            Some((kind, value, time_to_live))
        })
    }
}
