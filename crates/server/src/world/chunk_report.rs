use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config;
use crate::crash_report::{REPORTED, friendly_report, witty_comment};
use crate::file_util::{filename_date_time, sanitize_name};
use crate::log::{self, IO_THREAD};
use crate::system_report::{SystemReport, usable_space};

const LOW_DISK_SPACE: u64 = 67_108_864;
const REPORT_SPACE: u64 = 8192;
const DEBUG_FOLDER: &str = "debug";
const LOW_DISK_WARNING: &str = "Low disk space! Might not be able to save the world.";
const MISPLACED_TITLE: &str = "Chunk found in invalid location";
const ILLEGAL_STATE: &str = "java.lang.IllegalStateException";

#[derive(Clone, Copy)]
pub enum Storage {
    Chunk,
    Poi,
    Entities,
}

impl Storage {
    fn name(self) -> &'static str {
        match self {
            Storage::Chunk => "chunk",
            Storage::Poi => "poi",
            Storage::Entities => "entities",
        }
    }
}

#[derive(Clone, Copy)]
enum Io {
    Load,
    Save,
}

impl Io {
    fn verb(self) -> &'static str {
        match self {
            Io::Load => "load",
            Io::Save => "save",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Io::Load => "Chunk load failure",
            Io::Save => "Chunk save failure",
        }
    }
}

struct Report {
    title: &'static str,
    exception: String,
    categories: Vec<String>,
}

struct Root {
    level_id: String,
    world: PathBuf,
    admins_to_warn: AtomicBool,
}

#[derive(Clone)]
pub struct ChunkReporter {
    root: Arc<Root>,
    dimension: Arc<str>,
}

impl ChunkReporter {
    pub fn new(world: &Path) -> ChunkReporter {
        let level_id = world
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let root = Root {
            level_id,
            world: world.to_path_buf(),
            admins_to_warn: AtomicBool::new(false),
        };
        ChunkReporter {
            root: Arc::new(root),
            dimension: Arc::from(""),
        }
    }

    pub fn for_dimension(&self, dimension: &str) -> ChunkReporter {
        ChunkReporter {
            root: Arc::clone(&self.root),
            dimension: Arc::from(dimension),
        }
    }

    pub fn load_failed(&self, thread: &str, storage: Storage, pos: (i32, i32), exception: &str) {
        let report = Report {
            title: Io::Load.title(),
            exception: exception.to_owned(),
            categories: Vec::new(),
        };
        self.failed(thread, Io::Load, storage, pos, exception, report);
    }

    pub fn save_failed(&self, thread: &str, storage: Storage, pos: (i32, i32), exception: &str) {
        let report = Report {
            title: Io::Save.title(),
            exception: exception.to_owned(),
            categories: Vec::new(),
        };
        self.failed(thread, Io::Save, storage, pos, exception, report);
    }

    pub fn misplaced(
        &self,
        thread: &str,
        storage: Storage,
        requested: (i32, i32),
        stored: (i32, i32),
    ) {
        let exception = format!(
            "{ILLEGAL_STATE}: Retrieved chunk position {} does not match requested {}",
            position(stored),
            position(requested)
        );
        let logged = format!("{REPORTED}: {MISPLACED_TITLE}\nCaused by: {exception}");
        let category = format!(
            "-- Misplaced Chunk --\nDetails:\n\tStored Position: {}",
            position(stored)
        );
        let report = Report {
            title: MISPLACED_TITLE,
            exception,
            categories: vec![category],
        };
        self.failed(thread, Io::Load, storage, requested, &logged, report);
    }

    fn failed(
        &self,
        thread: &str,
        io: Io,
        storage: Storage,
        (x, z): (i32, i32),
        logged: &str,
        mut report: Report,
    ) {
        log::error_from(
            thread,
            &format!("Failed to {} chunk {x},{z}\n{logged}", io.verb()),
        );
        self.warn_on_low_disk_space(thread);
        report.categories.push(format!(
            "-- Chunk Info --\nDetails:\n\tLevel: {}\n\tDimension: {}\n\tStorage: {}\n\tPosition: {}",
            self.root.level_id,
            self.dimension,
            storage.name(),
            position((x, z))
        ));
        self.store(&report);
    }

    fn store(&self, report: &Report) {
        let debug = Path::new(DEBUG_FOLDER);
        if let Err(error) = fs::create_dir_all(debug) {
            log::warn_from(
                IO_THREAD,
                &format!("Failed to store chunk IO exception\n{error}"),
            );
            return;
        }
        if usable_space(debug).is_some_and(|space| space < REPORT_SPACE) {
            log::warn_from(
                IO_THREAD,
                &format!(
                    "Not storing chunk IO report due to low space on drive {}",
                    debug.display()
                ),
            );
            return;
        }
        let file = debug.join(format!(
            "chunk-{}-{}-server.txt",
            sanitize_name(&self.root.level_id),
            filename_date_time()
        ));
        let texts = config::chunk_io_report();
        let details = format!("{}\n", report.categories.join("\n\n"));
        let text = friendly_report(
            &texts.header,
            witty_comment(&texts.comments),
            report.title,
            &report.exception,
            &details,
            &SystemReport::new(),
        );
        match fs::write(&file, text) {
            Ok(()) => log::info_from(IO_THREAD, &format!("Saved details to {}", file.display())),
            Err(error) => {
                log::error_from(
                    IO_THREAD,
                    &format!("Could not save crash report to {}\n{error}", file.display()),
                );
                log::info_from(IO_THREAD, "Saved details to null");
            }
        }
    }

    pub fn warn_on_low_disk_space(&self, thread: &str) {
        if usable_space(&self.root.world).is_some_and(|space| space < LOW_DISK_SPACE) {
            log::warn_from(thread, LOW_DISK_WARNING);
            self.root.admins_to_warn.store(true, Ordering::Relaxed);
        }
    }

    pub fn take_admin_warning(&self) -> bool {
        self.root.admins_to_warn.swap(false, Ordering::Relaxed)
    }
}

fn position((x, z): (i32, i32)) -> String {
    format!("[{x}, {z}]")
}
