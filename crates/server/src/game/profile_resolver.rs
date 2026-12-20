use std::collections::HashMap;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use super::profile_cache::ProfileCache;

use calcite_java::uuid::uuid_to_string;
use calcite_nbt::Tag;

use super::Game;
use super::commands::Source;
use super::component::Component;
use super::text::Text;
use crate::messages::{Event, Profile, valid_player_name};
use crate::players::Cached;

const FETCH_THREAD: &str = "Download-1";

#[derive(Clone)]
pub enum Lookup {
    Name(String),
    Id(u128),
}

struct Pending {
    source: Source,
    lookup: Lookup,
    id: Option<u128>,
}

pub struct ProfileResolver {
    by_id: ProfileCache<u128>,
    by_name: ProfileCache<String>,
    pending: HashMap<u64, Pending>,
    next_request: u64,
}

impl ProfileResolver {
    pub fn new(idle: Duration, size: usize) -> ProfileResolver {
        ProfileResolver {
            by_id: ProfileCache::new(idle, size),
            by_name: ProfileCache::new(idle, size),
            pending: HashMap::new(),
            next_request: 0,
        }
    }
}

impl Game {
    pub(in crate::game) fn fetch_profile(&mut self, source: Source, lookup: Lookup) {
        let request = self.profiles.next_request;
        self.profiles.next_request += 1;
        self.profiles.pending.insert(
            request,
            Pending {
                source,
                lookup: lookup.clone(),
                id: None,
            },
        );
        let name = match lookup {
            Lookup::Id(id) => return self.fetch_by_id(request, id),
            Lookup::Name(name) => name,
        };
        if let Some(cached) = self.profiles.by_name.get(&name, Instant::now()) {
            return self.answer_fetch(request, cached);
        }
        if !valid_player_name(&name) {
            return self.answer_fetch(request, None);
        }
        let expired = match self.shared.user_cache.cached(&name) {
            Cached::Hit(profile) => return self.fetch_by_id(request, profile.id),
            Cached::Miss { expired } => expired,
        };
        let (services, events) = (
            Arc::clone(&self.shared.services),
            self.shared.events.clone(),
        );
        let offline = !self.shared.properties.online_mode;
        self.on_fetch_thread(request, move || {
            let lowered = name.to_lowercase();
            let found = services
                .find_profile_by_name(&lowered)
                .or_else(|| offline.then(|| Profile::offline(lowered)));
            let _ = events.send(Event::ProfileNamed {
                request,
                found,
                expired,
            });
        });
    }

    pub(in crate::game) fn profile_named(
        &mut self,
        request: u64,
        found: Option<Profile>,
        expired: bool,
    ) {
        self.shared.user_cache.complete(found.as_ref(), expired);
        match found {
            Some(profile) => self.fetch_by_id(request, profile.id),
            None => self.answer_fetch(request, None),
        }
    }

    fn fetch_by_id(&mut self, request: u64, id: u128) {
        if let Some(pending) = self.profiles.pending.get_mut(&request) {
            pending.id = Some(id);
        }
        if let Some(cached) = self.profiles.by_id.get(&id, Instant::now()) {
            return self.answer_fetch(request, cached);
        }
        let (services, events) = (
            Arc::clone(&self.shared.services),
            self.shared.events.clone(),
        );
        self.on_fetch_thread(request, move || {
            let profile = services.fetch_profile(id);
            let _ = events.send(Event::ProfileFetched { request, profile });
        });
    }

    fn on_fetch_thread(&mut self, request: u64, work: impl FnOnce() + Send + 'static) {
        if thread::Builder::new()
            .name(FETCH_THREAD.to_owned())
            .spawn(work)
            .is_err()
        {
            self.answer_fetch(request, None);
        }
    }

    fn answer_fetch(&mut self, request: u64, profile: Option<Profile>) {
        let _ = self
            .shared
            .events
            .send(Event::ProfileFetched { request, profile });
    }

    pub(in crate::game) fn profile_fetched(&mut self, request: u64, profile: Option<Profile>) {
        let Some(pending) = self.profiles.pending.remove(&request) else {
            return;
        };
        if let Some(id) = pending.id {
            self.profiles
                .by_id
                .insert_absent(id, profile.clone(), Instant::now());
        }
        let (key, argument) = match &pending.lookup {
            Lookup::Name(name) => {
                self.profiles
                    .by_name
                    .insert_absent(name.clone(), profile.clone(), Instant::now());
                ("name", name.clone())
            }
            Lookup::Id(id) => ("id", uuid_to_string(*id)),
        };
        match profile {
            Some(profile) => {
                let message = super::commands::fetched_profile_report(
                    &format!("commands.fetchprofile.{key}.success"),
                    Component::literal(argument),
                    &profile,
                );
                self.send_success(&pending.source, || message, false);
            }
            None => {
                let message = Text::translatable(
                    &format!("commands.fetchprofile.{key}.failure"),
                    vec![Tag::String(argument)],
                )
                .into_tag();
                self.send_failure(&pending.source, message);
            }
        }
    }
}
