use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;

use calcite_java::properties as java_properties;

use crate::config::Files;
use crate::log::{self, MAIN_THREAD};

const USAGE_STATS: &str = "calcite-usage-stats";
const CRASH_REPORTS: &str = "calcite-crash-reports";

#[derive(Clone, Copy, Default)]
struct Consent {
    usage_stats: bool,
    crash_reports: bool,
}

static CONSENT: OnceLock<Consent> = OnceLock::new();

pub fn load(eula: &Path, files: &Files) {
    let bytes = fs::read(eula).unwrap_or_default();
    let values =
        java_properties::parse(&java_properties::decode_latin1(&bytes)).unwrap_or_default();
    let answer = |key: &str| {
        values
            .get(key)
            .map(|value| value.trim().eq_ignore_ascii_case("true"))
    };
    let usage_stats = answer(USAGE_STATS);
    let crash_reports = answer(CRASH_REPORTS);
    if usage_stats.is_none() || crash_reports.is_none() {
        let separator = if bytes.last().is_some_and(|byte| *byte != b'\n') {
            "\n"
        } else {
            ""
        };
        ask(
            eula,
            files,
            separator,
            usage_stats.is_none(),
            crash_reports.is_none(),
        );
    }
    CONSENT.get_or_init(|| Consent {
        usage_stats: usage_stats.unwrap_or(false),
        crash_reports: crash_reports.unwrap_or(false),
    });
}

pub fn usage_stats() -> bool {
    CONSENT.get().is_some_and(|consent| consent.usage_stats)
}

pub fn crash_reports() -> bool {
    CONSENT.get().is_some_and(|consent| consent.crash_reports)
}

fn ask(eula: &Path, files: &Files, separator: &str, usage_stats: bool, crash_reports: bool) {
    let mut lines = separator.to_owned();
    for comment in &files.consent_comments {
        lines.push_str(&format!("#{comment}\n"));
    }
    for (missing, key) in [(usage_stats, USAGE_STATS), (crash_reports, CRASH_REPORTS)] {
        if missing {
            lines.push_str(&format!("{key}=false\n"));
        }
    }
    let written = OpenOptions::new()
        .append(true)
        .open(eula)
        .and_then(|mut file| file.write_all(lines.as_bytes()));
    match written {
        Ok(()) => log::info_from(MAIN_THREAD, &files.consent_notice),
        Err(error) => log::warn_from(
            MAIN_THREAD,
            &format!(
                "Failed to save {}\n{}",
                eula.display(),
                calcite_java::file_exception(eula, &error)
            ),
        ),
    }
}
