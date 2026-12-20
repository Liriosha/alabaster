use calcite_random::{LegacyRandom, RandomSource};

pub fn set_large_feature_seed(random: &mut LegacyRandom, seed: i64, [x, z]: [i32; 2]) {
    random.set_seed(seed);
    let x_scale = random.next_long();
    let z_scale = random.next_long();
    random.set_seed(i64::from(x).wrapping_mul(x_scale) ^ i64::from(z).wrapping_mul(z_scale) ^ seed);
}

pub fn set_large_feature_with_salt(
    random: &mut LegacyRandom,
    seed: i64,
    x: i32,
    z: i32,
    salt: i32,
) {
    let value = i64::from(x)
        .wrapping_mul(341_873_128_712)
        .wrapping_add(i64::from(z).wrapping_mul(132_897_987_541))
        .wrapping_add(seed)
        .wrapping_add(i64::from(salt));
    random.set_seed(value);
}

pub fn random_between_inclusive(random: &mut impl RandomSource, min: i32, max: i32) -> i32 {
    random.next_int_bounded(max - min + 1) + min
}
