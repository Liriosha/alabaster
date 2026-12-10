use calcite_random::{LegacyRandom, RandomSource};

use super::kinds::MemoryKind;

pub const DEFAULT_SCAN_RATE: i32 = 20;

pub trait Sensor<C: ?Sized> {
    fn scan_rate(&self) -> i32 {
        DEFAULT_SCAN_RATE
    }

    fn requires(&self) -> Vec<MemoryKind>;

    fn sense(&mut self, mob: &mut C);
}

pub struct SensorSlot<S: ?Sized> {
    time_to_tick: i64,
    pub sensor: Box<S>,
}

impl<S: ?Sized> SensorSlot<S> {
    pub fn new<C: ?Sized>(sensor: Box<S>, random: &mut LegacyRandom) -> SensorSlot<S>
    where
        S: Sensor<C>,
    {
        let time_to_tick = i64::from(random.next_int_bounded(sensor.scan_rate()));
        SensorSlot {
            time_to_tick,
            sensor,
        }
    }

    pub fn due<C: ?Sized>(&mut self) -> bool
    where
        S: Sensor<C>,
    {
        self.time_to_tick -= 1;
        if self.time_to_tick > 0 {
            return false;
        }
        self.time_to_tick = i64::from(self.sensor.scan_rate());
        true
    }
}
