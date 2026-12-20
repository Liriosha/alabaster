use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use flate2::Compression;
use flate2::write::GzEncoder;
use jiff::civil::Date;
use jiff::{Timestamp, ZonedDateTime};

const FOLDER: &str = "logs";
const LATEST: &str = "latest.log";
const ROLLED_SUFFIX: &str = ".log";
const COMPRESSED_SUFFIX: &str = ".gz";
const COMPRESSION_SUFFIXES: [&str; 7] =
    [".gz", ".zip", ".bz2", ".deflate", ".pack200", ".xz", ".zst"];
const MAX_INDEX: i32 = 7;

struct LogFile {
    file: Option<File>,
    period: Date,
    next_rollover: Timestamp,
}

static LOG_FILE: Mutex<Option<LogFile>> = Mutex::new(None);

pub fn open(started: SystemTime) {
    let latest = latest_path();
    let existing = fs::metadata(&latest).ok();
    let file_time = existing.as_ref().map(file_time);
    let period = file_time
        .unwrap_or_else(Timestamp::now)
        .to_zoned_datetime(calcite_java::time_zone::default_zone())
        .date();
    if let (Some(metadata), Some(time)) = (&existing, file_time)
        && time < Timestamp::try_from(started).unwrap_or(Timestamp::UNIX_EPOCH)
        && metadata.len() >= 1
    {
        roll(period);
    }
    let log = LogFile {
        file: open_latest(),
        period,
        next_rollover: next_day_start(period),
    };
    if let Ok(mut slot) = LOG_FILE.lock() {
        *slot = Some(log);
    }
}

pub fn write(now: &ZonedDateTime, line: &str) {
    let Ok(mut slot) = LOG_FILE.lock() else {
        return;
    };
    let Some(log) = slot.as_mut() else {
        return;
    };
    if now.timestamp() >= log.next_rollover {
        let rolled = log.period;
        log.period = now.date();
        log.next_rollover = next_day_start(log.period);
        log.file = None;
        roll(rolled);
        log.file = open_latest();
    }
    if let Some(file) = log.file.as_mut()
        && let Err(error) = file.write_all(line.as_bytes())
    {
        eprintln!("Unable to write to {}: {error}", latest_path().display());
        log.file = None;
    }
}

fn latest_path() -> PathBuf {
    Path::new(FOLDER).join(LATEST)
}

fn open_latest() -> Option<File> {
    let opened = fs::create_dir_all(FOLDER).and_then(|()| {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(latest_path())
    });
    opened
        .map_err(|error| eprintln!("Unable to open {}: {error}", latest_path().display()))
        .ok()
}

fn file_time(metadata: &fs::Metadata) -> Timestamp {
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| Timestamp::try_from(time).ok());
    modified
        .and_then(|time| Timestamp::from_millisecond(time.as_millisecond()).ok())
        .unwrap_or(Timestamp::UNIX_EPOCH)
}

fn next_day_start(day: Date) -> Timestamp {
    day.tomorrow()
        .and_then(|next| next.to_zoned_datetime(calcite_java::time_zone::default_zone()))
        .map_or(Timestamp::MAX, |start| start.timestamp())
}

fn roll(date: Date) {
    let index = purge(date);
    let latest = latest_path();
    if fs::metadata(&latest).map_or(true, |metadata| metadata.len() == 0) {
        let _ = fs::remove_file(&latest);
        return;
    }
    let renamed = rolled_path(date, index, false);
    if let Err(error) = fs::rename(&latest, &renamed) {
        eprintln!(
            "Unable to move {} to {}: {error}",
            latest.display(),
            renamed.display()
        );
        return;
    }
    if let Err(error) = compress(&renamed, &rolled_path(date, index, true)) {
        eprintln!("Unable to compress {}: {error}", renamed.display());
    }
}

fn rolled_path(date: Date, index: i32, compressed: bool) -> PathBuf {
    let suffix = if compressed { COMPRESSED_SUFFIX } else { "" };
    Path::new(FOLDER).join(format!("{date}-{index}{ROLLED_SUFFIX}{suffix}"))
}

fn compress(source: &Path, destination: &Path) -> io::Result<()> {
    let bytes = fs::read(source)?;
    let mut encoder = GzEncoder::new(File::create(destination)?, Compression::default());
    encoder.write_all(&bytes)?;
    encoder.finish()?;
    fs::remove_file(source)
}

fn purge(date: Date) -> i32 {
    let mut eligible = eligible_files(date);
    let mut rename = eligible
        .last_key_value()
        .is_some_and(|(index, _)| *index >= MAX_INDEX);
    while eligible.len() >= MAX_INDEX as usize {
        let Some((_, oldest)) = eligible.pop_first() else {
            break;
        };
        if let Err(error) = fs::remove_file(&oldest) {
            eprintln!("Unable to delete {}, {error}", oldest.display());
            break;
        }
        rename = true;
    }
    if rename {
        for (index, path) in &eligible {
            let compressed = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    COMPRESSION_SUFFIXES
                        .iter()
                        .any(|suffix| name.ends_with(suffix))
                });
            if fs::rename(path, rolled_path(date, index - 1, compressed)).is_err() {
                return 1;
            }
        }
    }
    match eligible.last_key_value().map(|(index, _)| *index) {
        Some(index) if index < MAX_INDEX => index + 1,
        Some(_) => MAX_INDEX,
        None => 1,
    }
}

fn eligible_files(date: Date) -> BTreeMap<i32, PathBuf> {
    let prefix = format!("{date}-");
    let mut eligible = BTreeMap::new();
    for entry in fs::read_dir(FOLDER).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix(&prefix) else {
            continue;
        };
        let digits = rest
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(rest.len());
        if digits == 0 || !rest[digits..].starts_with(ROLLED_SUFFIX) {
            continue;
        }
        if let Ok(index) = rest[..digits].parse::<i32>() {
            eligible.insert(index, entry.path());
        }
    }
    eligible
}
