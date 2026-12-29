use crate::clock::Moment;
use std::fs;
use std::path::PathBuf;

use jiff::Timestamp;
use jiff::tz::TimeZone;

use super::super::Game;
use super::info::InfoId;
use crate::log;

const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>";
const SUITE: &str = "testsuite";
const MILLIS_PER_SECOND: f64 = 1000.0;

#[derive(Default)]
pub enum Reporter {
    #[default]
    Log,
    JUnit(JUnitReport),
}

pub struct JUnitReport {
    destination: PathBuf,
    timestamp: String,
    started: Moment,
    cases: Vec<String>,
}

impl Reporter {
    pub fn junit(destination: PathBuf) -> Reporter {
        Reporter::JUnit(JUnitReport {
            destination,
            timestamp: iso_instant(Timestamp::now()),
            started: Moment::now(),
            cases: Vec::new(),
        })
    }
}

fn short_pos([x, y, z]: [i32; 3]) -> String {
    format!("{x}, {y}, {z}")
}

fn seconds(millis: u128) -> String {
    calcite_java::double_to_string(millis as f64 / MILLIS_PER_SECOND)
}

fn iso_instant(time: Timestamp) -> String {
    let time = time.to_zoned_datetime(TimeZone::UTC);
    let nanos = time.subsec_nanosecond();
    let fraction = match nanos {
        0 => String::new(),
        _ if nanos % 1_000_000 == 0 => format!(".{:03}", nanos / 1_000_000),
        _ if nanos % 1_000 == 0 => format!(".{:06}", nanos / 1_000),
        _ => format!(".{nanos:09}"),
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{fraction}Z",
        time.year(),
        time.month(),
        time.day(),
        time.hour(),
        time.minute(),
        time.second()
    )
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' => out.push_str("&#9;"),
            other => out.push(other),
        }
    }
    out
}

impl Game {
    fn test_case(&self, id: InfoId) -> String {
        let info = &self.game_tests.infos[id];
        format!(
            "<testcase classname=\"{}\" name=\"{}\" time=\"{}\"",
            escape(&info.test.structure),
            escape(info.id()),
            seconds(info.run_time())
        )
    }

    pub(in crate::game) fn report_global_success(&mut self, id: InfoId) {
        if !matches!(self.game_tests.reporter, Reporter::JUnit(_)) {
            return;
        }
        let case = format!("{}/>", self.test_case(id));
        if let Reporter::JUnit(report) = &mut self.game_tests.reporter {
            report.cases.push(case);
        }
    }

    pub(in crate::game) fn report_global_failure(&mut self, id: InfoId) {
        let info = &self.game_tests.infos[id];
        let Some(error) = &info.error else {
            return;
        };
        let at = short_pos(info.block.unwrap_or_default());
        let required = info.test.required;
        if !matches!(self.game_tests.reporter, Reporter::JUnit(_)) {
            if required {
                log::error(&format!(
                    "{} failed at {at}! {}",
                    info.id(),
                    error.message()
                ));
            } else {
                log::warn(&format!(
                    "(optional) {} failed at {at}. {}",
                    info.id(),
                    error.message()
                ));
            }
            return;
        }
        let result = if required { "failure" } else { "skipped" };
        let message = escape(&format!("({at}) {}", error.message()));
        let case = format!(
            "{}><{result} message=\"{message}\"/></testcase>",
            self.test_case(id)
        );
        if let Reporter::JUnit(report) = &mut self.game_tests.reporter {
            report.cases.push(case);
        }
    }

    pub(in crate::game) fn finish_global_report(&mut self) {
        let Reporter::JUnit(report) = &self.game_tests.reporter else {
            return;
        };
        let time = seconds(report.started.elapsed().as_millis());
        let attributes = format!(
            "time=\"{time}\" timestamp=\"{}\"",
            escape(&report.timestamp)
        );
        let suite = if report.cases.is_empty() {
            format!("<{SUITE} {attributes}/>")
        } else {
            format!("<{SUITE} {attributes}>{}</{SUITE}>", report.cases.concat())
        };
        let document = format!("{DECLARATION}<{SUITE}>{suite}</{SUITE}>");
        if let Err(error) = fs::write(&report.destination, document) {
            panic!("Couldn't save test report: {error}");
        }
    }
}
