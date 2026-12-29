use calcite_protocol::play::{self, DataValue, Particle};

use super::pose::Pose;
use crate::game::component::{self, Component};

pub trait Synced: Clone {
    fn same(&self, other: &Self) -> bool;
    fn packed(&self) -> DataValue;
}

impl Synced for u8 {
    fn same(&self, other: &u8) -> bool {
        self == other
    }

    fn packed(&self) -> DataValue {
        DataValue::Byte(*self)
    }
}

impl Synced for bool {
    fn same(&self, other: &bool) -> bool {
        self == other
    }

    fn packed(&self) -> DataValue {
        DataValue::Boolean(*self)
    }
}

impl Synced for Vec<Particle> {
    fn same(&self, other: &Vec<Particle>) -> bool {
        self.len() == other.len()
            && self.iter().zip(other).all(|(mine, theirs)| {
                mine.color.is_none() && theirs.color.is_none() && mine.kind == theirs.kind
            })
    }

    fn packed(&self) -> DataValue {
        DataValue::Particles(self.clone())
    }
}

impl Synced for i32 {
    fn same(&self, other: &i32) -> bool {
        self == other
    }

    fn packed(&self) -> DataValue {
        DataValue::Int(*self)
    }
}

impl Synced for f32 {
    fn same(&self, other: &f32) -> bool {
        self.to_bits() == other.to_bits() || self.is_nan() && other.is_nan()
    }

    fn packed(&self) -> DataValue {
        DataValue::Float(*self)
    }
}

impl Synced for Pose {
    fn same(&self, other: &Pose) -> bool {
        self == other
    }

    fn packed(&self) -> DataValue {
        DataValue::Pose(self.id())
    }
}

impl Synced for Option<[i32; 3]> {
    fn same(&self, other: &Option<[i32; 3]>) -> bool {
        self == other
    }

    fn packed(&self) -> DataValue {
        DataValue::OptionalBlockPos(self.map(play::pack_position))
    }
}

impl Synced for Option<i32> {
    fn same(&self, other: &Option<i32>) -> bool {
        self == other
    }

    fn packed(&self) -> DataValue {
        DataValue::OptionalUnsignedInt(*self)
    }
}

impl Synced for Option<Component> {
    fn same(&self, other: &Option<Component>) -> bool {
        self == other
    }

    fn packed(&self) -> DataValue {
        DataValue::OptionalComponent(self.as_ref().map(component::encode))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Arm(pub i32);

impl Synced for Arm {
    fn same(&self, other: &Arm) -> bool {
        self == other
    }

    fn packed(&self) -> DataValue {
        DataValue::Arm(self.0)
    }
}

pub struct Tracked<T> {
    pub value: T,
    initial: T,
    pub dirty: bool,
}

impl<T: Synced> Tracked<T> {
    pub fn new(value: T) -> Tracked<T> {
        Tracked {
            initial: value.clone(),
            value,
            dirty: false,
        }
    }

    pub fn non_default(&self, index: u8, values: &mut Vec<(u8, DataValue)>) {
        if !self.value.same(&self.initial) {
            values.push((index, self.value.packed()));
        }
    }

    pub fn set(&mut self, value: T) {
        if !value.same(&self.value) {
            self.value = value;
            self.dirty = true;
        }
    }

    pub fn pack(&mut self, index: u8, packed: &mut Vec<(u8, DataValue)>) {
        if self.dirty {
            self.dirty = false;
            packed.push((index, self.value.packed()));
        }
    }
}
