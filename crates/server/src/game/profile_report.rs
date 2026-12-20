use crate::clock::Moment;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use calcite_data::VERSION_ID;
use calcite_java::{format_fixed, hash_map_order, string_hash};

use super::profiler::{SEPARATOR, Section};

const ROOT: &str = "root";
const UNSPECIFIED: &str = "unspecified";
const NANOS_PER_MILLISECOND: u64 = 1_000_000;
const NANOS_PER_SECOND: f32 = 1.0E9;
const TICKS_PER_SECOND: i32 = 20;
const PERCENT: f64 = 100.0;
const LISTED_RESULTS: usize = 2;

pub struct Sections {
    entries: HashMap<String, Section>,
    started: Moment,
    start_tick: i32,
}

struct Field {
    name: String,
    percentage: f64,
    global: f64,
    count: u64,
}

#[derive(Default)]
struct CounterTotals {
    own: u64,
    total: u64,
    children: HashMap<String, CounterTotals>,
}

impl CounterTotals {
    fn add<'a>(&mut self, mut path: impl Iterator<Item = &'a str>, value: u64) {
        self.total += value;
        match path.next() {
            Some(segment) => self
                .children
                .entry(segment.to_owned())
                .or_default()
                .add(path, value),
            None => self.own += value,
        }
    }
}

impl Sections {
    pub fn new(start_tick: i32) -> Sections {
        Sections {
            entries: HashMap::new(),
            started: Moment::now(),
            start_tick,
        }
    }

    pub fn entry(&mut self, path: &str) -> &mut Section {
        if !self.entries.contains_key(path) {
            self.entries.insert(path.to_owned(), Section::default());
        }
        self.entries
            .get_mut(path)
            .expect("the entry was just added")
    }

    pub fn nanos(&self) -> u64 {
        self.started.elapsed().as_nanos() as u64
    }

    pub fn ticks(&self, end_tick: i32) -> i32 {
        end_tick - self.start_tick
    }

    pub fn report(&self, header: &str, comment: &str, nanos: u64, ticks: i32) -> String {
        let per_second = ticks as f32 / (nanos as f32 / NANOS_PER_SECOND);
        let mut out = format!("---- {header} ----\n// {comment}\n\n");
        out.push_str(&format!(
            "Version: {VERSION_ID}\nTime span: {} ms\nTick span: {ticks} ticks\n",
            nanos / NANOS_PER_MILLISECOND
        ));
        out.push_str(&format!("// This is approximately {} ticks per second. It should be {TICKS_PER_SECOND} ticks per second\n\n", format_fixed(f64::from(per_second), 2)));
        out.push_str("--- BEGIN PROFILE DUMP ---\n\n");
        out.push_str(&self.tree(ticks));
        out.push_str("--- END PROFILE DUMP ---\n\n");
        let counters = self.counters();
        if !counters.is_empty() {
            out.push_str("--- BEGIN COUNTER DUMP ---\n\n");
            for (counter, totals) in &counters {
                out.push_str(&format!("-- Counter: {counter} --\n"));
                if let Some(root) = totals.children.get(ROOT) {
                    counter_lines(&mut out, 0, ROOT, root, ticks);
                }
                out.push_str("\n\n");
            }
            out.push_str("--- END COUNTER DUMP ---\n\n");
        }
        out
    }

    pub fn tree(&self, ticks: i32) -> String {
        let mut out = String::new();
        self.tree_lines(&mut out, 0, ROOT, ticks);
        out
    }

    fn tree_lines(&self, out: &mut String, depth: usize, path: &str, ticks: i32) {
        if let Some(section) = self.entries.get(path) {
            for (counter, value) in section.counters.iter() {
                out.push_str(&format!(
                    "{}#{counter} {value}/{}\n",
                    indent(depth),
                    value / ticks as u64
                ));
            }
        }
        let fields = self.times(path);
        if fields.len() < LISTED_RESULTS {
            return;
        }
        for field in fields {
            let per_tick = format_fixed(f64::from(field.count as f32 / ticks as f32), 0);
            out.push_str(&format!(
                "{}{}({}/{per_tick}) - {}%/{}%\n",
                indent(depth),
                field.name,
                field.count,
                format_fixed(field.percentage, 2),
                format_fixed(field.global, 2)
            ));
            if field.name != UNSPECIFIED {
                self.tree_lines(
                    out,
                    depth + 1,
                    &format!("{path}{SEPARATOR}{}", field.name),
                    ticks,
                );
            }
        }
    }

    fn times(&self, path: &str) -> Vec<Field> {
        let duration = |key: &str| self.entries.get(key).map_or(0, |section| section.duration);
        let mut global_time = duration(ROOT);
        let own_time = duration(path);
        let own_count = self.entries.get(path).map_or(0, |section| section.count);
        let prefix = format!("{path}{SEPARATOR}");
        let children: Vec<(&str, &Section)> = self
            .entries
            .iter()
            .filter_map(|(key, section)| {
                key.strip_prefix(&prefix)
                    .filter(|rest| !rest.is_empty() && !rest.contains(SEPARATOR))
                    .map(|name| (name, section))
            })
            .collect();
        let mut total_time: u64 = children.iter().map(|(_, section)| section.duration).sum();
        let old_time = total_time as f32;
        total_time = total_time.max(own_time);
        global_time = global_time.max(total_time);
        let mut fields: Vec<Field> = children
            .iter()
            .map(|(name, section)| Field {
                name: (*name).to_owned(),
                percentage: section.duration as f64 * PERCENT / total_time as f64,
                global: section.duration as f64 * PERCENT / global_time as f64,
                count: section.count,
            })
            .collect();
        let total = total_time as f32;
        if total > old_time {
            let rest = f64::from(total - old_time);
            fields.push(Field {
                name: UNSPECIFIED.to_owned(),
                percentage: rest * PERCENT / total_time as f64,
                global: rest * PERCENT / global_time as f64,
                count: own_count,
            });
        }
        fields.sort_by(|a, b| {
            b.percentage
                .partial_cmp(&a.percentage)
                .unwrap_or(Ordering::Equal)
                .then_with(|| b.name.cmp(&a.name))
        });
        fields
    }

    fn counters(&self) -> BTreeMap<String, CounterTotals> {
        let mut totals: BTreeMap<String, CounterTotals> = BTreeMap::new();
        for (path, section) in &self.entries {
            for (counter, value) in section.counters.iter() {
                totals
                    .entry(counter.clone())
                    .or_default()
                    .add(path.split(SEPARATOR), *value);
            }
        }
        totals
    }
}

fn indent(depth: usize) -> String {
    format!("[{depth:02}] {}", "|   ".repeat(depth))
}

fn counter_lines(out: &mut String, depth: usize, name: &str, totals: &CounterTotals, ticks: i32) {
    let ticks = ticks as u64;
    out.push_str(&format!(
        "{}{name} total:{}/{} average: {}/{}\n",
        indent(depth),
        totals.own,
        totals.total,
        totals.own / ticks,
        totals.total / ticks
    ));
    let names: Vec<&String> = totals.children.keys().collect();
    let hashes: Vec<i32> = names.iter().map(|name| string_hash(name)).collect();
    let mut ordered: Vec<&String> = hash_map_order(&hashes)
        .into_iter()
        .map(|index| names[index])
        .collect();
    ordered.sort_by_key(|name| std::cmp::Reverse(totals.children[*name].total));
    for child in ordered {
        counter_lines(out, depth + 1, child, &totals.children[child], ticks as i32);
    }
}
