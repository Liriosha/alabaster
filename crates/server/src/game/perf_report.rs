use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::Path;

use flate2::Crc;
use jiff::ZonedDateTime;
use jiff::fmt::strtime;

use super::metrics::Metrics;
use super::profile_report::Sections;
use crate::crash_report::witty_comment;
use crate::file_util::sanitize_name;
use crate::{config, log};

const PROFILING_DIR: &str = "debug/profiling";
const SUFFIX: &str = ".zip";
const SYSTEM_FILE: &str = "system.txt";
const TEMP_PREFIX: &str = "minecraft-profiling";
const METRICS_DIR: &str = "server/metrics";
const DEVIATIONS_DIR: &str = "server/deviations/ticktime";
const PROFILE_FILE: &str = "server/profiling.txt";
const DEVIATION_DATE: &str = "%Y-%m-%d_%H.%M.%S.%3f";
const MAX_FILE_NAME: usize = 255;
const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_RECORD: u32 = 0x0605_4b50;
const ZIP_VERSION: u16 = 20;
const RESERVED: [&str; 5] = ["CON", "PRN", "AUX", "NUL", "CLOCK$"];
const NUMBERED: [&str; 2] = ["COM", "LPT"];

fn reserved(name: &str) -> bool {
    let upper = name.to_uppercase();
    let stem = upper.split('.').next().unwrap_or_default();
    let numbered = NUMBERED.iter().any(|prefix| {
        stem.strip_prefix(prefix)
            .is_some_and(|rest| matches!(rest.as_bytes(), [b'1'..=b'9']))
    });
    name.ends_with('.') || RESERVED.contains(&stem) || numbered
}

pub fn available_name(base: &str) -> io::Result<String> {
    let dir = Path::new(PROFILING_DIR);
    fs::create_dir_all(dir)?;
    let sanitized = sanitize_name(base);
    let base = if reserved(&sanitized) {
        format!("_{sanitized}_")
    } else {
        sanitized
    };
    let base: String = base.chars().take(MAX_FILE_NAME - SUFFIX.len()).collect();
    let mut count = 0;
    loop {
        let name = if count == 0 {
            format!("{base}{SUFFIX}")
        } else {
            format!("{base} ({count}){SUFFIX}")
        };
        if !dir.join(&name).exists() {
            return Ok(name);
        }
        count += 1;
    }
}

pub struct Deviation {
    pub tick: i32,
    pub time: ZonedDateTime,
    pub sections: Sections,
    pub nanos: u64,
}

pub struct Report {
    pub metrics: Metrics,
    pub deviations: Vec<Deviation>,
    pub profile: Option<(Sections, u64, i32)>,
    pub debug: Vec<(String, String)>,
}

pub fn write_report(name: &str, system: &str, report: &Report) -> io::Result<()> {
    let temp = std::env::temp_dir().join(format!(
        "{TEMP_PREFIX}{}",
        RandomState::new().hash_one(name)
    ));
    let files = report_files(&temp, report);
    let removed = fs::remove_dir_all(&temp);
    let files = files?;
    removed?;
    let mut entries: Vec<(&str, &[u8])> = vec![(SYSTEM_FILE, system.as_bytes())];
    entries.extend(
        files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_bytes())),
    );
    let path = Path::new(PROFILING_DIR).join(name);
    fs::write(&path, stored_zip(&entries))?;
    log::info_from(log::IO_THREAD, &format!("Compressed to {}", path.display()));
    Ok(())
}

fn report_files(temp: &Path, report: &Report) -> io::Result<Vec<(String, String)>> {
    let texts = config::profile_report();
    let mut files = Vec::new();
    for (category, csv) in report.metrics.files() {
        let path = format!("{METRICS_DIR}/{category}.csv");
        write_temp(temp, &path, &csv)?;
        log::info_from(
            log::IO_THREAD,
            &format!("Flushed metrics to {}", temp.join(&path).display()),
        );
        files.push((path, csv));
    }
    for deviation in &report.deviations {
        let stamp = strtime::format(DEVIATION_DATE, &deviation.time).unwrap_or_default();
        let path = format!("{DEVIATIONS_DIR}/{}@{stamp}.txt", deviation.tick);
        let text = deviation.sections.report(
            &texts.header,
            witty_comment(&texts.comments),
            deviation.nanos,
            deviation.sections.ticks(deviation.tick),
        );
        write_temp(temp, &path, &text)?;
        files.push((path, text));
    }
    if let Some((sections, nanos, ticks)) = &report.profile {
        let text = sections.report(
            &texts.header,
            witty_comment(&texts.comments),
            *nanos,
            *ticks,
        );
        write_temp(temp, PROFILE_FILE, &text)?;
        files.push((PROFILE_FILE.to_owned(), text));
    }
    for (path, text) in &report.debug {
        write_temp(temp, path, text)?;
        files.push((path.clone(), text.clone()));
    }
    Ok(files)
}

fn write_temp(temp: &Path, path: &str, text: &str) -> io::Result<()> {
    let file = temp.join(path);
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(file, text)
}

fn entry_header(signature: u32, central: bool, (name, data): (&str, &[u8])) -> Vec<u8> {
    let mut crc = Crc::new();
    crc.update(data);
    let mut bytes = Vec::new();
    bytes.extend(signature.to_le_bytes());
    if central {
        bytes.extend(ZIP_VERSION.to_le_bytes());
    }
    bytes.extend(ZIP_VERSION.to_le_bytes());
    bytes.extend([0u8; 8]);
    bytes.extend(crc.sum().to_le_bytes());
    bytes.extend((data.len() as u32).to_le_bytes());
    bytes.extend((data.len() as u32).to_le_bytes());
    bytes.extend((name.len() as u16).to_le_bytes());
    bytes.extend(0u16.to_le_bytes());
    bytes
}

fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for &(name, data) in entries {
        let offset = out.len() as u32;
        out.extend(entry_header(LOCAL_HEADER, false, (name, data)));
        out.extend(name.as_bytes());
        out.extend(data);
        central.extend(entry_header(CENTRAL_HEADER, true, (name, data)));
        central.extend([0u8; 10]);
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    let count = entries.len() as u16;
    out.extend(&central);
    out.extend(END_RECORD.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(central_offset.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}
