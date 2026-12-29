use std::sync::OnceLock;

use crate::environment::AttributeTrack;

#[derive(Debug)]
pub struct TimeMarkerData {
    pub name: &'static str,
    pub ticks: i32,
    pub show_in_commands: bool,
}

#[derive(Debug)]
pub struct TimelineData {
    pub name: &'static str,
    pub clock: &'static str,
    pub period_ticks: Option<i32>,
    pub time_markers: &'static [TimeMarkerData],
    pub tracks: Vec<AttributeTrack>,
}

static TIMELINES: OnceLock<Vec<TimelineData>> = OnceLock::new();

pub fn install_timelines(timelines: Vec<TimelineData>) {
    if TIMELINES.set(timelines).is_err() {
        panic!("the timelines are installed once per process");
    }
}

pub fn timelines() -> &'static [TimelineData] {
    TIMELINES
        .get()
        .expect("the world registries are loaded before timelines are read")
}
