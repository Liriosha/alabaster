use std::time::{Duration, Instant};

use calcite_worldgen::definition::settings;
use calcite_worldgen::{
    BiomeRegion, BiomeSource, CarverBiomes, LastResult, NoiseGenerator, ParameterList, ProtoChunk,
    RandomState,
};

const CHUNKS: i32 = 64;
const STEPS: [&str; 4] = ["create_biomes", "fill_from_noise", "build_surface", "carve"];

fn main() {
    let rounds: usize = std::env::args()
        .nth(1)
        .map_or(6, |rounds| rounds.parse().expect("rounds is a number"));
    let settings = settings("minecraft:overworld").expect("overworld settings exist");
    let state = RandomState::new(0, settings);
    let generator = NoiseGenerator::new(settings);
    if std::env::args().nth(2).as_deref() == Some("fill") {
        fill_only(&state, &generator, rounds);
        return;
    }
    let list = ParameterList::preset("minecraft:overworld").expect("the overworld preset exists");
    let source = BiomeSource::MultiNoise(&list);
    let mut last = LastResult::default();
    let mut best = [Duration::MAX; 4];
    for _ in 0..rounds {
        let mut totals = [Duration::ZERO; 4];
        let mut carver_biomes = CarverBiomes::default();
        for index in 0..CHUNKS {
            let [x, z] = [index % 8 * 3, index / 8 * 3];
            let mut chunks: Vec<ProtoChunk> = Vec::new();
            for neighbor in 0..9 {
                let mut chunk =
                    ProtoChunk::new(x + neighbor % 3 - 1, z + neighbor / 3 - 1, -64, 384);
                let start = Instant::now();
                source.create_biomes(&state, &mut chunk, &mut last);
                if neighbor == 4 {
                    totals[0] += start.elapsed();
                }
                chunks.push(chunk);
            }
            let region = BiomeRegion::new(0, std::array::from_fn(|index| &chunks[index]));
            let chunk = &mut chunks[4];
            let start = Instant::now();
            let mut noise = generator
                .noise_chunk(&state, chunk)
                .expect("the overworld has terrain");
            generator.fill_from_noise(&state, &mut noise, chunk);
            let filled = Instant::now();
            generator.build_surface(&state, &mut noise, &region, chunk);
            let surfaced = Instant::now();
            generator.carve_cached(
                &state,
                &mut noise,
                &source,
                &mut last,
                &mut carver_biomes,
                chunk,
            );
            totals[1] += filled - start;
            totals[2] += surfaced - filled;
            totals[3] += surfaced.elapsed();
        }
        for (best, total) in best.iter_mut().zip(totals) {
            *best = (*best).min(total);
        }
    }
    for (step, total) in STEPS.iter().zip(best) {
        println!(
            "{step} {:.3} ms",
            total.as_secs_f64() * 1000.0 / f64::from(CHUNKS)
        );
    }
}

fn fill_only(state: &RandomState, generator: &NoiseGenerator, rounds: usize) {
    let mut best = Duration::MAX;
    for _ in 0..rounds {
        let start = Instant::now();
        for index in 0..CHUNKS {
            let mut chunk = ProtoChunk::new(index % 8 * 3, index / 8 * 3, -64, 384);
            let mut noise = generator
                .noise_chunk(state, &chunk)
                .expect("the overworld has terrain");
            generator.fill_from_noise(state, &mut noise, &mut chunk);
        }
        best = best.min(start.elapsed());
    }
    println!(
        "fill_from_noise {:.3} ms",
        best.as_secs_f64() * 1000.0 / f64::from(CHUNKS)
    );
}
