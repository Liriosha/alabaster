use std::collections::HashMap;

use calcite_random::{LegacyRandom, PositionalRandomFactory, RandomSource};
use calcite_worldgen::names;

use crate::definition::{AliasDef, PoolId};

const POOL_KEY: &str = "ResourceKey[minecraft:worldgen/template_pool / ";

pub struct Aliases(HashMap<PoolId, PoolId>);

fn entry(alias: PoolId, target: PoolId) -> String {
    format!(
        "{POOL_KEY}{}]={POOL_KEY}{}]",
        names::name(alias),
        names::name(target)
    )
}

fn bind(alias: PoolId, target: PoolId, out: &mut HashMap<PoolId, PoolId>) -> Result<(), String> {
    match out.insert(alias, target) {
        Some(bound) => Err(format!(
            "java.lang.IllegalArgumentException: Multiple entries with same key: {} and {}",
            entry(alias, target),
            entry(alias, bound)
        )),
        None => Ok(()),
    }
}

fn weighted<T: Copy>(entries: &[(T, i32)], random: &mut impl RandomSource) -> T {
    let total: i32 = entries.iter().map(|(_, weight)| weight).sum();
    let mut selection = random.next_int_bounded(total);
    for &(value, weight) in entries {
        selection -= weight;
        if selection < 0 {
            return value;
        }
    }
    unreachable!("a weighted pick below the total weight always lands on an entry")
}

fn resolve(
    binding: &AliasDef,
    random: &mut impl RandomSource,
    out: &mut HashMap<PoolId, PoolId>,
) -> Result<(), String> {
    match binding {
        AliasDef::Direct { alias, target } => bind(*alias, *target, out),
        AliasDef::Random { alias, targets } => {
            let target = weighted(targets, random);
            bind(*alias, target, out)
        }
        AliasDef::RandomGroup { groups } => weighted(groups, random)
            .iter()
            .try_for_each(|group| resolve(group, random, out)),
    }
}

impl Aliases {
    pub fn new(bindings: &[AliasDef], [x, y, z]: [i32; 3], seed: i64) -> Result<Aliases, String> {
        let mut map = HashMap::new();
        if !bindings.is_empty() {
            let mut random = LegacyRandom::new(seed).fork_positional().at(x, y, z);
            for binding in bindings {
                resolve(binding, &mut random, &mut map)?;
            }
        }
        Ok(Aliases(map))
    }

    pub fn empty() -> Aliases {
        Aliases(HashMap::new())
    }

    pub fn lookup(&self, pool: PoolId) -> PoolId {
        self.0.get(&pool).copied().unwrap_or(pool)
    }
}
