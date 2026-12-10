use std::thread;
use std::time::Instant;

use calcite_pathfinding::{Path, PathTypeCache, PathfinderMob, SearchLimits};

use super::level::{Layout, Level, Region};
use super::mob::{Profile, profile};
use super::script::{REGION_OFFSET, number, position, print};

const BATCHES: usize = 10;

fn search(
    layout: &Layout,
    cache: &mut PathTypeCache,
    profile: &mut Profile,
    words: &[&str],
) -> Option<Path> {
    let range: f32 = number(words[0]);
    let limits = SearchLimits {
        max_path_length: range,
        reach_range: number(words[1]),
        max_visited_nodes_multiplier: number(words[3]),
    };
    profile.finder.set_max_visited_nodes(number(words[2]));
    let targets: Vec<[i32; 3]> = words[4..].iter().map(|word| position(word)).collect();
    let center = profile.mob.path_body().block_position();
    let region = Region::around(layout, center, (range + REGION_OFFSET as f32) as i32);
    profile
        .finder
        .find_path(&region, Some(cache), &mut profile.mob, &targets, &limits)
}

fn printed(path: Option<&Path>) -> Vec<String> {
    let mut lines = Vec::new();
    print(&mut lines, "path", path);
    lines
}

fn profiles(definition: &[&str], at: [f64; 3], count: usize) -> Vec<Profile> {
    (0..count)
        .map(|_| {
            let mut profile = profile(definition);
            profile.mob.position = at;
            profile
        })
        .collect()
}

fn sequential(
    layout: &Layout,
    cache: &mut PathTypeCache,
    mobs: &mut [Profile],
    words: &[&str],
) -> Vec<Vec<String>> {
    mobs.iter_mut()
        .map(|mob| printed(search(layout, cache, mob, words).as_ref()))
        .collect()
}

fn parallel(
    layout: &Layout,
    cache: &mut PathTypeCache,
    mobs: &mut [Profile],
    recorders: &mut [PathTypeCache],
    words: &[&str],
) -> Vec<Vec<String>> {
    assert!(
        cache.is_fresh(),
        "parallel searches need a cache without stale entries"
    );
    let level: &PathTypeCache = cache;
    let paths = thread::scope(|scope| {
        let workers: Vec<_> = mobs
            .iter_mut()
            .zip(recorders.iter_mut())
            .map(|(mob, recorder)| {
                scope.spawn(move || {
                    recorder.record_from(level);
                    printed(search(layout, recorder, mob, words).as_ref())
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().expect("a search thread finishes"))
            .collect()
    });
    for recorder in recorders.iter() {
        cache.replay(recorder);
    }
    paths
}

pub fn compare(
    timings: &mut Vec<String>,
    level: &Level,
    definition: &[&str],
    at: [f64; 3],
    words: &[&str],
) {
    let count: usize = number(words[2]);
    let search_words = &words[3..];
    let mut mobs = profiles(definition, at, count);
    let mut sequential_cache = level.cache.clone();
    let expected = sequential(
        &level.layout,
        &mut sequential_cache,
        &mut mobs,
        search_words,
    );
    let mut mobs = profiles(definition, at, count);
    let mut recorders: Vec<PathTypeCache> = (0..count).map(|_| PathTypeCache::recorder()).collect();
    let mut parallel_cache = level.cache.clone();
    let actual = parallel(
        &level.layout,
        &mut parallel_cache,
        &mut mobs,
        &mut recorders,
        search_words,
    );
    assert!(
        actual == expected,
        "parallel searches found other paths than sequential ones"
    );
    assert!(
        parallel_cache == sequential_cache,
        "replaying the recorders left the cache in another state"
    );
    let (mut sequential_best, mut parallel_best) = (u128::MAX, u128::MAX);
    for _ in 0..BATCHES {
        let mut cache = level.cache.clone();
        let mut mobs = profiles(definition, at, count);
        let start = Instant::now();
        sequential(&level.layout, &mut cache, &mut mobs, search_words);
        sequential_best = sequential_best.min(start.elapsed().as_nanos());
        let mut cache = level.cache.clone();
        let mut mobs = profiles(definition, at, count);
        let start = Instant::now();
        parallel(
            &level.layout,
            &mut cache,
            &mut mobs,
            &mut recorders,
            search_words,
        );
        parallel_best = parallel_best.min(start.elapsed().as_nanos());
    }
    timings.push(format!(
        "timing ours parallel {} {count} searches: {} us one after another, {} us in parallel with replay",
        words[1],
        sequential_best / 1000,
        parallel_best / 1000
    ));
}
