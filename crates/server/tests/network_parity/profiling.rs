use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use calcite_gamefiles::zip::ZipArchive;

use super::pair::Pair;

pub const GROUP: &str = "profiling";

const REPORT_WAIT: Duration = Duration::from_secs(3);
const BEFORE: &[&str] = &[
    "perf stop",
    "jfr stop",
    "debug stop",
    "perf start",
    "perf start",
    "perf stop",
];
const AFTER: &[&str] = &["perf stop", "jfr stop"];
const TIMED_LINES: [&str; 3] = [
    "Stopped performance profiling after ",
    "Created debug report in ",
    "Compressed to debug/profiling/",
];
const IO_WORKER: &str = "[IO-Worker-";
const MASKED: &str = "masked";
const REPORTS: &str = "debug/profiling";
const PORTED_FILES: [&str; 4] = [
    "system.txt",
    "server/metrics/ticking.csv",
    "server/metrics/cpu.csv",
    "server/profiling.txt",
];
const HEADERS: [&str; 2] = ["server/metrics/ticking.csv", "server/metrics/cpu.csv"];
const PROFILE: &str = "server/profiling.txt";
const DEVIATIONS: &str = "server/deviations/ticktime/";
const PROFILE_HEAD: usize = 10;
const COMMENT_LINE: usize = 1;
const TREE_END: &str = "--- END PROFILE DUMP ---";
const UNSPECIFIED: &str = "unspecified";

pub fn drive(pair: &mut Pair) {
    for line in BEFORE {
        pair.run_console_answered(&[line]);
    }
    pair.rest(REPORT_WAIT);
    for line in AFTER {
        pair.run_console_answered(&[line]);
    }
}

pub fn compare_reports(pair: &Pair) -> Vec<String> {
    let (Some(vanilla), Some(ours)) = (report(&pair.vanilla.dir), report(&pair.ours.dir)) else {
        let listing = |dir: &Path| {
            fs::read_dir(dir.join(REPORTS)).map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
            })
        };
        return vec![format!(
            "perf left no report in debug/profiling: vanilla {:?}, ours {:?}",
            listing(&pair.vanilla.dir),
            listing(&pair.ours.dir)
        )];
    };
    let mut failures = Vec::new();
    for name in PORTED_FILES {
        if ours.entry(name).is_none() {
            failures.push(format!("our perf report lacks {name}"));
        }
    }
    for name in HEADERS {
        let header = |archive: &ZipArchive| text(archive, name).lines().next().map(str::to_owned);
        if header(&vanilla) != header(&ours) {
            failures.push(format!(
                "{name} header: vanilla {:?}, ours {:?}",
                header(&vanilla),
                header(&ours)
            ));
        }
    }
    let (vanilla_profile, our_profile) = (text(&vanilla, PROFILE), text(&ours, PROFILE));
    if masked_head(&vanilla_profile) != masked_head(&our_profile) {
        failures.push(format!(
            "profiling.txt head: vanilla {:?}, ours {:?}",
            masked_head(&vanilla_profile),
            masked_head(&our_profile)
        ));
    }
    if top_sections(&vanilla_profile) != top_sections(&our_profile) {
        failures.push(format!(
            "profiling.txt top sections: vanilla {:?}, ours {:?}",
            top_sections(&vanilla_profile),
            top_sections(&our_profile)
        ));
    }
    for entry in ours
        .entries()
        .iter()
        .filter(|entry| entry.name.starts_with(DEVIATIONS))
    {
        if !deviation_name(&entry.name[DEVIATIONS.len()..]) {
            failures.push(format!("deviation report name {}", entry.name));
        }
    }
    failures
}

fn report(dir: &Path) -> Option<ZipArchive> {
    let entry = fs::read_dir(dir.join(REPORTS))
        .ok()?
        .flatten()
        .find(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "zip")
        })?;
    ZipArchive::open(&entry.path()).ok()
}

fn text(archive: &ZipArchive, name: &str) -> String {
    archive
        .entry(name)
        .and_then(|entry| archive.read(entry).ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

fn masked_head(profile: &str) -> Vec<String> {
    profile
        .lines()
        .take(PROFILE_HEAD)
        .enumerate()
        .map(|(index, line)| {
            if index == COMMENT_LINE {
                MASKED.to_owned()
            } else {
                line.replace(|c: char| c.is_ascii_digit(), "0")
            }
        })
        .collect()
}

fn top_sections(profile: &str) -> BTreeSet<String> {
    profile
        .lines()
        .skip(PROFILE_HEAD)
        .take_while(|line| *line != TREE_END)
        .filter_map(|line| line.strip_prefix("[00] "))
        .filter_map(|line| line.split('(').next())
        .filter(|name| *name != UNSPECIFIED)
        .map(str::to_owned)
        .collect()
}

fn deviation_name(name: &str) -> bool {
    let Some((tick, stamp)) = name
        .strip_suffix(".txt")
        .and_then(|name| name.split_once('@'))
    else {
        return false;
    };
    let shape: String = stamp
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect();
    tick.parse::<i32>().is_ok() && shape == "0000-00-00_00.00.00.000"
}

pub fn masked_profiling(record: &str) -> String {
    let record = masked_io_worker(record);
    for prefix in TIMED_LINES {
        if let Some(start) = record.find(prefix) {
            return format!("{}{MASKED}", &record[..start + prefix.len()]);
        }
    }
    record
}

fn masked_io_worker(record: &str) -> String {
    let Some(rest) = record.strip_prefix(IO_WORKER) else {
        return record.to_owned();
    };
    let digits = rest
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(rest.len());
    format!("{IO_WORKER}N{}", &rest[digits..])
}
