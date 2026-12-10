use std::ops::{Add, AddAssign};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

const SPEED_VARIABLE: &str = "CALCITE_CLOCK_SPEED";

static SPEED: AtomicU32 = AtomicU32::new(1);

pub fn read_speed() {
    let speed = std::env::var(SPEED_VARIABLE)
        .ok()
        .and_then(|value| value.parse().ok())
        .filter(|speed| *speed > 0);
    SPEED.store(speed.unwrap_or(1), Ordering::Relaxed);
}

fn speed() -> u32 {
    SPEED.load(Ordering::Relaxed)
}

pub fn real(game: Duration) -> Duration {
    match speed() {
        1 => game,
        speed => game / speed,
    }
}

fn game(real: Duration) -> Duration {
    match speed() {
        1 => real,
        speed => real.saturating_mul(speed),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Moment(Instant);

impl Moment {
    pub fn now() -> Moment {
        Moment(Instant::now())
    }

    pub fn real(self) -> Instant {
        self.0
    }

    pub fn elapsed(self) -> Duration {
        game(self.0.elapsed())
    }

    pub fn duration_since(self, earlier: Moment) -> Duration {
        game(self.0.duration_since(earlier.0))
    }

    pub fn saturating_duration_since(self, earlier: Moment) -> Duration {
        game(self.0.saturating_duration_since(earlier.0))
    }

    pub fn real_since(self, earlier: Moment) -> Duration {
        self.0.saturating_duration_since(earlier.0)
    }
}

impl Add<Duration> for Moment {
    type Output = Moment;

    fn add(self, game: Duration) -> Moment {
        Moment(self.0 + real(game))
    }
}

impl AddAssign<Duration> for Moment {
    fn add_assign(&mut self, game: Duration) {
        self.0 += real(game);
    }
}
