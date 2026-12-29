use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use calcite_java::date::{JavaDate, ListDateFormat};
use calcite_java::gson::{self, Json, Style};
use calcite_java::uuid::uuid_to_string;
use jiff::Span;
use serde_json::Value;

use super::entries::name_and_id;
use super::stored::{read_array, text};
use crate::log;
use crate::messages::Profile;

use crate::log::MAIN_THREAD;
const COMPACT: Style = Style {
    pretty: false,
    html_safe: true,
};
const MOST_RECENT_KEPT: usize = 1000;

struct Info {
    profile: Profile,
    expires: JavaDate,
    last_access: AtomicU64,
}

pub struct UserCache {
    path: PathBuf,
    by_name: HashMap<String, Arc<Info>>,
    by_id: HashMap<u128, Arc<Info>>,
    operations: u64,
}

pub enum Cached {
    Hit(Profile),
    Miss { expired: bool },
}

impl UserCache {
    pub fn load(path: &Path) -> Result<UserCache, String> {
        let elements = match read_array(path) {
            Ok(elements) => elements.unwrap_or_default(),
            Err(error) => {
                log::warn_from(
                    MAIN_THREAD,
                    &format!(
                        "Failed to load profile cache {}\n{}",
                        path.display(),
                        error.describe()
                    ),
                );
                Vec::new()
            }
        };
        let mut entries = Vec::new();
        let mut dates = ListDateFormat::default();
        for element in &elements {
            if let Some(entry) = read_entry(element, &mut dates)? {
                entries.push(entry);
            }
        }
        let mut cache = UserCache {
            path: path.to_owned(),
            by_name: HashMap::new(),
            by_id: HashMap::new(),
            operations: 0,
        };
        for (profile, expires) in entries.into_iter().rev() {
            cache.add(profile, expires);
        }
        Ok(cache)
    }

    fn next_operation(&mut self) -> u64 {
        self.operations += 1;
        self.operations
    }

    fn add(&mut self, profile: Profile, expires: JavaDate) {
        let info = Arc::new(Info {
            profile,
            expires,
            last_access: AtomicU64::new(self.next_operation()),
        });
        self.by_name
            .insert(info.profile.name.to_lowercase(), Arc::clone(&info));
        self.by_id.insert(info.profile.id, info);
    }

    pub fn remember(&mut self, profile: &Profile) -> Option<String> {
        let old_name = self.by_id(profile.id).map(|known| known.name);
        let expires = calcite_java::time_zone::now()
            .checked_add(Span::new().months(1))
            .map_or_else(
                |_| JavaDate::now(),
                |expires| JavaDate::of(expires.timestamp()),
            );
        self.add(profile.clone(), expires);
        self.save();
        old_name
    }

    pub fn get(
        &mut self,
        name: &str,
        lookup: impl FnOnce(&str) -> Option<Profile>,
    ) -> Option<Profile> {
        match self.cached(name) {
            Cached::Hit(profile) => Some(profile),
            Cached::Miss { expired } => {
                let found = lookup(&name.to_lowercase());
                self.complete(found.as_ref(), expired);
                found
            }
        }
    }

    pub fn holds(&self, name: &str) -> bool {
        self.by_name
            .get(&name.to_lowercase())
            .is_some_and(|info| JavaDate::now() < info.expires)
    }

    pub fn by_id(&mut self, id: u128) -> Option<Profile> {
        let info = Arc::clone(self.by_id.get(&id)?);
        info.last_access
            .store(self.next_operation(), Ordering::Relaxed);
        Some(info.profile.clone())
    }

    pub fn cached(&mut self, name: &str) -> Cached {
        let Some(info) = self.by_name.get(&name.to_lowercase()).cloned() else {
            return Cached::Miss { expired: false };
        };
        if JavaDate::now() >= info.expires {
            self.by_id.remove(&info.profile.id);
            self.by_name.remove(&info.profile.name.to_lowercase());
            return Cached::Miss { expired: true };
        }
        info.last_access
            .store(self.next_operation(), Ordering::Relaxed);
        Cached::Hit(info.profile.clone())
    }

    pub fn complete(&mut self, found: Option<&Profile>, expired: bool) {
        match found {
            Some(profile) => {
                self.remember(profile);
            }
            None if expired => self.save(),
            None => {}
        }
    }

    pub fn save(&self) {
        let dates = ListDateFormat::default();
        let mut infos: Vec<&Arc<Info>> = self.by_id.values().collect();
        infos.sort_by_key(|info| Reverse(info.last_access.load(Ordering::Relaxed)));
        let objects = infos
            .into_iter()
            .take(MOST_RECENT_KEPT)
            .map(|info| {
                Json::Object(vec![
                    (
                        "uuid".to_owned(),
                        Json::Text(uuid_to_string(info.profile.id)),
                    ),
                    ("name".to_owned(), Json::Text(info.profile.name.clone())),
                    (
                        "expiresOn".to_owned(),
                        Json::Text(dates.format(info.expires)),
                    ),
                ])
            })
            .collect();
        if let Err(error) = fs::write(&self.path, gson::to_string(&Json::Array(objects), COMPACT)) {
            log::warn(&format!("Failed to save {}: {error}", self.path.display()));
        }
    }
}

fn read_entry(
    element: &Value,
    dates: &mut ListDateFormat,
) -> Result<Option<(Profile, JavaDate)>, String> {
    let Value::Object(object) = element else {
        return Ok(None);
    };
    let Some(profile) = name_and_id(object)? else {
        return Ok(None);
    };
    let Some(date) = text(object, "expiresOn")? else {
        return Ok(None);
    };
    match dates.parse(&date) {
        Some(expires) => Ok(Some((profile, expires))),
        None => {
            log::warn_from(
                MAIN_THREAD,
                &format!(
                    "Failed to parse date {date}
java.text.ParseException: Unparseable date: \"{date}\""
                ),
            );
            Ok(None)
        }
    }
}
