mod progress;
mod regions;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use calcite_protocol::Component;
use calcite_world::{WorldGenSettings, dimension_folder};

use crate::log;
use crate::options::Options;
use progress::{Kind, Progress, Status, status_key};
use regions::{FileToUpgrade, Storage, files_to_upgrade, upgrade};

use crate::log::MAIN_THREAD;
const UPGRADER_THREAD: &str = "World Upgrader #0";
const OVERWORLD: &str = "minecraft:overworld";
const POLL: Duration = Duration::from_secs(1);
const STORAGES: [(Kind, &str, &str); 3] = [
    (Kind::Entities, "entities", "Upgrading entities"),
    (Kind::Poi, "poi", "Upgrading POIs"),
    (Kind::Chunks, "region", "Upgrading blocks"),
];

struct Dimension {
    name: String,
    generator: String,
}

pub fn run_if_asked(world: &Path, settings: Option<&WorldGenSettings>, options: &Options) {
    let recreate = options.has("recreateRegionFiles");
    if !options.has("forceUpgrade") && !recreate {
        return;
    }
    log::info_from(MAIN_THREAD, "Forcing world upgrade!");
    let loaded;
    let settings = match settings {
        Some(settings) => settings,
        None => match WorldGenSettings::load(&world.join("data")) {
            Ok(settings) => {
                loaded = settings;
                &loaded
            }
            Err(_) => return,
        },
    };
    let mut dimensions: Vec<Dimension> = settings
        .dimensions
        .iter()
        .map(|dimension| Dimension {
            name: dimension.name.clone(),
            generator: dimension.generator.clone(),
        })
        .collect();
    dimensions.sort_by_key(|dimension| dimension.name != OVERWORLD);
    force_upgrade(world, dimensions, options.has("eraseCache"), recreate);
}

fn force_upgrade(world: &Path, dimensions: Vec<Dimension>, erase_cache: bool, recreate: bool) {
    let progress = Arc::new(Progress::new());
    let worker = {
        let progress = Arc::clone(&progress);
        let world = world.to_path_buf();
        thread::Builder::new()
            .name(UPGRADER_THREAD.to_owned())
            .spawn(move || guarded_work(&world, &dimensions, (erase_cache, recreate), &progress))
    };
    let Ok(worker) = worker else {
        log::error_from(MAIN_THREAD, "Error upgrading world");
        return;
    };
    report_until_finished(&progress);
    let _ = worker.join();
}

fn report_until_finished(progress: &Progress) {
    let mut last = None;
    while !progress.read(|state| state.finished) {
        let key = progress.read(status_key);
        if last != Some(key) {
            last = Some(key);
            log::info_from(
                MAIN_THREAD,
                &Component::translatable(key, Vec::new()).plain_text(),
            );
        }
        let (done, total) =
            progress.read(|state| (state.converted + state.skipped, state.total_chunks));
        if total > 0 {
            let percent = calcite_java::mth::floor(f64::from(done as f32 / total as f32 * 100.0));
            log::info_from(
                MAIN_THREAD,
                &format!("{percent}% completed ({done} / {total} chunks)..."),
            );
        }
        thread::sleep(POLL);
    }
}

fn guarded_work(world: &Path, dimensions: &[Dimension], flags: (bool, bool), progress: &Progress) {
    if catch_unwind(AssertUnwindSafe(|| {
        work(world, dimensions, flags, progress)
    }))
    .is_err()
    {
        log::error_from(UPGRADER_THREAD, "Error upgrading world");
        progress.update(|state| {
            state.status = Status::Failed;
            state.finished = true;
        });
    }
}

fn work(
    world: &Path,
    dimensions: &[Dimension],
    (erase_cache, recreate): (bool, bool),
    progress: &Progress,
) {
    let started = Instant::now();
    for (kind, folder, announcement) in STORAGES {
        log::info_from(UPGRADER_THREAD, announcement);
        progress.reset(kind);
        let storages: Vec<(Storage, Vec<FileToUpgrade>)> = dimensions
            .iter()
            .map(|dimension| {
                let storage = Storage {
                    kind,
                    folder: dimension_folder(world, &dimension.name).join(folder),
                    dimension: &dimension.name,
                    generator: &dimension.generator,
                    erase_cache,
                    recreate,
                };
                let files = files_to_upgrade(&storage.folder);
                let chunks: usize = files.iter().map(FileToUpgrade::chunk_count).sum();
                progress.update(|state| state.total_chunks += chunks);
                (storage, files)
            })
            .collect();
        for (storage, files) in storages {
            upgrade(&storage, files, progress);
        }
    }
    log::info_from(
        UPGRADER_THREAD,
        &format!(
            "World optimization finished after {} seconds",
            started.elapsed().as_millis() / 1000
        ),
    );
    progress.update(|state| state.finished = true);
}
