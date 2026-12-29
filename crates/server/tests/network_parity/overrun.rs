use std::net::SocketAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::pair::{Pair, Stopper};
use super::progress::last_step;

struct Watched {
    group: &'static str,
    started: Instant,
    limit: Duration,
    stopper: Stopper,
    addresses: [(&'static str, SocketAddr); 2],
    overran: Option<String>,
    killed: bool,
}

impl Watched {
    fn last_steps(&self) -> String {
        let steps: Vec<String> = self
            .addresses
            .iter()
            .filter_map(|(side, address)| last_step(*address).map(|step| format!("{side} {step}")))
            .collect();
        if steps.is_empty() {
            "none".to_owned()
        } else {
            steps.join(", ")
        }
    }
}

#[derive(Default)]
pub struct Overruns(Mutex<Vec<Watched>>);

impl Overruns {
    pub fn watch(
        &self,
        group: &'static str,
        started: Instant,
        limit: Option<Duration>,
        pair: &Pair,
    ) {
        let Some(limit) = limit else {
            return;
        };
        let (vanilla, ours) = pair.addresses();
        self.0
            .lock()
            .expect("no overrun check panicked")
            .push(Watched {
                group,
                started,
                limit,
                stopper: pair.stopper(),
                addresses: [("vanilla", vanilla), ("ours", ours)],
                overran: None,
                killed: false,
            });
    }

    pub fn check(&self) {
        for watched in self.0.lock().expect("no overrun check panicked").iter_mut() {
            if watched.overran.is_none() && watched.started.elapsed() > watched.limit {
                let message = format!(
                    "ran longer than its limit of {} s and its servers were killed; last step: {}",
                    watched.limit.as_secs(),
                    watched.last_steps()
                );
                eprintln!("{} {message}", watched.group);
                watched.overran = Some(message);
            }
            if watched.overran.is_some() && !watched.killed {
                watched.killed = watched.stopper.kill();
            }
        }
    }

    pub fn finish(&self, group: &str) -> Option<String> {
        let mut watched = self.0.lock().expect("no overrun check panicked");
        let at = watched.iter().position(|watched| watched.group == group)?;
        watched.swap_remove(at).overran
    }
}
