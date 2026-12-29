use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;
use std::time::Duration;

const DURATIONS: &str = "calcite-parity-durations.tsv";
const REPLAYED: &str = "replayed";
const SLOWED: &str = "replayed at clock speed 1";
const LIVE: &str = "live";
const OVERRUN_FACTOR: u32 = 5;
const SHORTEST_LIMIT: Duration = Duration::from_secs(180);
const SLOWEST_SHOWN: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Replayed,
    Slowed,
    Live,
}

impl Kind {
    pub fn of(replayed: bool) -> Kind {
        if replayed { Kind::Replayed } else { Kind::Live }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Replayed => REPLAYED,
            Kind::Slowed => SLOWED,
            Kind::Live => LIVE,
        }
    }

    fn named(name: &str) -> Option<Kind> {
        [Kind::Replayed, Kind::Slowed, Kind::Live]
            .into_iter()
            .find(|kind| kind.name() == name)
    }
}

pub struct Timed<'a> {
    pub group: &'a str,
    pub kind: Kind,
    pub duration: Duration,
    pub passed: bool,
}

pub struct Remembered(BTreeMap<(String, Kind), u128>);

fn durations_file() -> PathBuf {
    env::temp_dir().join(DURATIONS)
}

impl Remembered {
    pub fn load() -> Remembered {
        Remembered(
            fs::read_to_string(durations_file())
                .unwrap_or_default()
                .lines()
                .filter_map(|line| {
                    let mut fields = line.split('\t');
                    let (name, kind, millis) = (fields.next()?, fields.next()?, fields.next()?);
                    Some(((name.to_owned(), Kind::named(kind)?), millis.parse().ok()?))
                })
                .collect(),
        )
    }

    fn millis(&self, group: &str, kind: Kind) -> Option<u128> {
        self.0.get(&(group.to_owned(), kind)).copied()
    }

    pub fn longest_first(&self, groups: &[(&str, Kind)]) -> Vec<usize> {
        let mut order: Vec<usize> = (0..groups.len()).collect();
        order.sort_by_key(|&index| {
            let (group, kind) = groups[index];
            std::cmp::Reverse(self.millis(group, kind).unwrap_or(u128::MAX))
        });
        order
    }

    pub fn limit(&self, group: &str, kind: Kind) -> Option<Duration> {
        let millis = self.millis(group, kind)?;
        let usual = Duration::from_millis(u64::try_from(millis).unwrap_or(u64::MAX));
        Some(usual.saturating_mul(OVERRUN_FACTOR).max(SHORTEST_LIMIT))
    }
}

pub fn remember(measured: &[Timed], known: &[&str]) {
    let mut durations = Remembered::load().0;
    durations.retain(|(name, _), _| known.contains(&name.as_str()));
    for timed in measured.iter().filter(|timed| timed.passed) {
        durations.insert(
            (timed.group.to_owned(), timed.kind),
            timed.duration.as_millis(),
        );
    }
    let text: String = durations
        .iter()
        .map(|((name, kind), millis)| format!("{name}\t{}\t{millis}\n", kind.name()))
        .collect();
    let partial = durations_file().with_extension(format!("{}", process::id()));
    fs::write(&partial, text).expect("the temp folder is writable");
    fs::rename(&partial, durations_file()).expect("the temp folder is writable");
}

pub fn report_slowest(measured: &[Timed]) {
    let mut slowest: Vec<&Timed> = measured.iter().collect();
    slowest.sort_by_key(|timed| std::cmp::Reverse(timed.duration));
    eprintln!("slowest groups:");
    for timed in slowest.into_iter().take(SLOWEST_SHOWN) {
        let outcome = if timed.passed { "" } else { ", failed" };
        eprintln!(
            "  {:>8.1} s  {} ({}{outcome})",
            timed.duration.as_secs_f64(),
            timed.group,
            timed.kind.name()
        );
    }
}
