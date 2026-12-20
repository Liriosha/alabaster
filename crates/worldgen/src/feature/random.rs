use calcite_random::{RandomSource, XoroshiroPositionalRandomFactory, XoroshiroRandom};

const FLOAT_UNIT: f32 = 5.960_464_5e-8;
const DOUBLE_UNIT: f64 = 1.110_223_024_625_156_5e-16;

pub fn set_decoration_seed(random: &mut impl RandomSource, seed: i64, x: i32, z: i32) -> i64 {
    random.set_seed(seed);
    let x_scale = random.next_long() | 1;
    let z_scale = random.next_long() | 1;
    let result = i64::from(x)
        .wrapping_mul(x_scale)
        .wrapping_add(i64::from(z).wrapping_mul(z_scale))
        ^ seed;
    random.set_seed(result);
    result
}

pub struct WorldgenRandom {
    inner: XoroshiroRandom,
    next_next_gaussian: Option<f64>,
}

impl WorldgenRandom {
    pub fn new(inner: XoroshiroRandom) -> WorldgenRandom {
        WorldgenRandom {
            inner,
            next_next_gaussian: None,
        }
    }

    fn next(&mut self, bits: u32) -> i32 {
        ((self.inner.next_long() as u64) >> (64 - bits)) as i32
    }

    pub fn set_decoration_seed(&mut self, seed: i64, x: i32, z: i32) -> i64 {
        set_decoration_seed(self, seed, x, z)
    }

    pub fn set_feature_seed(&mut self, seed: i64, index: usize, step: usize) {
        self.set_seed(
            seed.wrapping_add(index as i64)
                .wrapping_add(10_000 * step as i64),
        );
    }
}

impl RandomSource for WorldgenRandom {
    type Positional = XoroshiroPositionalRandomFactory;

    fn fork(&mut self) -> WorldgenRandom {
        unreachable!("features never fork the decoration random")
    }

    fn fork_positional(&mut self) -> XoroshiroPositionalRandomFactory {
        self.inner.fork_positional()
    }

    fn set_seed(&mut self, seed: i64) {
        self.inner.set_seed(seed);
    }

    fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    fn next_int_bounded(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "Bound must be positive");
        if bound & (bound - 1) == 0 {
            return ((i64::from(bound) * i64::from(self.next(31))) >> 31) as i32;
        }
        loop {
            let sample = self.next(31);
            let modulo = sample % bound;
            if sample.wrapping_sub(modulo).wrapping_add(bound - 1) >= 0 {
                return modulo;
            }
        }
    }

    fn next_long(&mut self) -> i64 {
        let upper = self.next(32);
        let lower = self.next(32);
        (i64::from(upper) << 32).wrapping_add(i64::from(lower))
    }

    fn next_boolean(&mut self) -> bool {
        self.next(1) != 0
    }

    fn next_float(&mut self) -> f32 {
        self.next(24) as f32 * FLOAT_UNIT
    }

    fn next_double(&mut self) -> f64 {
        let upper = self.next(26);
        let lower = self.next(27);
        ((i64::from(upper) << 27) + i64::from(lower)) as f64 * DOUBLE_UNIT
    }

    fn next_gaussian(&mut self) -> f64 {
        if let Some(value) = self.next_next_gaussian.take() {
            return value;
        }
        loop {
            let x = 2.0 * self.next_double() - 1.0;
            let y = 2.0 * self.next_double() - 1.0;
            let radius_squared = x * x + y * y;
            if radius_squared < 1.0 && radius_squared != 0.0 {
                let multiplier = (-2.0 * calcite_math::log(radius_squared) / radius_squared).sqrt();
                self.next_next_gaussian = Some(y * multiplier);
                return x * multiplier;
            }
        }
    }
}
