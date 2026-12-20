use crate::clock::Moment;
use std::time::Duration;

use calcite_random::{LegacyRandom, RandomSource, shuffle, unique_seed};

use super::Game;
use crate::favicon;
use crate::status::{SampleEntry, StatusReplies, StatusSnapshot};

const STATUS_EXPIRY: Duration = Duration::from_secs(5);
const MAX_SAMPLE: usize = 12;
const ANONYMOUS_NAME: &str = "Anonymous Player";

pub struct StatusRefresh {
    built: Option<Moment>,
    status: Option<Vec<u8>>,
    published: Option<Vec<String>>,
    random: LegacyRandom,
}

impl Default for StatusRefresh {
    fn default() -> StatusRefresh {
        StatusRefresh {
            built: None,
            status: None,
            published: None,
            random: LegacyRandom::new(unique_seed()),
        }
    }
}

impl Game {
    pub(super) fn refresh_status(&mut self) {
        let now = Moment::now();
        if !self
            .status_refresh
            .built
            .is_some_and(|built| now.duration_since(built) < STATUS_EXPIRY)
        {
            self.status_refresh.built = Some(now);
            self.status_refresh.status = Some(self.build_status());
            self.status_refresh.published = None;
        }
        self.publish_status();
    }

    fn build_status(&mut self) -> Vec<u8> {
        let players: Vec<SampleEntry> = self
            .in_game()
            .map(|(_, player)| SampleEntry {
                id: if player.allows_listing() {
                    player.profile.id
                } else {
                    0
                },
                name: if player.allows_listing() {
                    player.profile.name.clone()
                } else {
                    ANONYMOUS_NAME.to_owned()
                },
            })
            .collect();
        let online = players.len() as i32;
        let sample = if self.shared.properties.hide_online_players {
            Vec::new()
        } else {
            self.sample(players)
        };
        let favicon_url = self.shared.favicon.as_deref().map(favicon::data_url);
        let snapshot = StatusSnapshot {
            favicon: favicon_url.as_deref(),
            online,
            sample: &sample,
            enforces_secure_chat: self
                .shared
                .services
                .enforces_secure_profile(&self.shared.properties),
        };
        StatusReplies::build(&self.shared.properties, &snapshot, Vec::new())
            .status
            .unwrap_or_default()
    }

    fn sample(&mut self, mut players: Vec<SampleEntry>) -> Vec<SampleEntry> {
        let size = players.len().min(MAX_SAMPLE);
        let spare = (players.len() - size) as i32;
        let random = &mut self.status_refresh.random;
        let offset = if spare <= 0 {
            0
        } else {
            random.next_int_bounded(spare + 1) as usize
        };
        let mut sample: Vec<SampleEntry> = players.drain(offset..offset + size).collect();
        shuffle(&mut sample, random);
        sample
    }

    fn publish_status(&mut self) {
        let players: Vec<String> = self
            .in_game()
            .map(|(_, player)| player.profile.name.clone())
            .collect();
        if self.status_refresh.published.as_ref() == Some(&players) {
            return;
        }
        self.status_refresh.published = Some(players.clone());
        self.publish_management_status();
        let status = self
            .status_refresh
            .status
            .clone()
            .filter(|status| !status.is_empty());
        self.shared.status.replace(StatusReplies::with_status(
            &self.shared.properties,
            status,
            players,
        ));
    }
}
