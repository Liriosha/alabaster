use std::thread;
use std::time::Duration;

use calcite_java::JavaHashMap;
use calcite_java::gson::{self, Json, Style};
use serde_json::Value;

use super::Services;
use super::discovery::Service;
use super::http::{Failure, current_thread};
use super::session::lenient_uuid;
use crate::log;
use crate::messages::Profile;

const GET_BY_NAME: &str = "getByName";
const NAME_PLACEHOLDER: &str = "{name}";
const GET_MANY_BY_NAME: &str = "getManyByName";
const ENTRIES_PER_PAGE: usize = 10;
const MAX_FAILURES: usize = 3;
const PAGE_DELAY: Duration = Duration::from_millis(100);
const FAILURE_DELAY: Duration = Duration::from_millis(750);
const COMPACT: Style = Style {
    pretty: false,
    html_safe: true,
};

pub enum Lookup {
    Found(Profile),
    Missing(String),
    Failed(String, String),
}

impl Services {
    pub fn find_profile_by_name(&self, name: &str) -> Option<Profile> {
        let fetched = self
            .url(Service::Profiles, GET_BY_NAME)
            .and_then(|url| {
                self.http
                    .get(&url.replace(NAME_PLACEHOLDER, &name.to_lowercase()))
            })
            .and_then(|body| body.map(|body| name_and_id(&body)).transpose());
        match fetched {
            Ok(profile) => profile.flatten(),
            Err(failure) => {
                log::warn_from(
                    &current_thread(),
                    &format!(
                        "Couldn't find profile with name: {name}\n{}",
                        failure.exception()
                    ),
                );
                None
            }
        }
    }
}

impl Services {
    pub fn find_profiles_by_names<E>(
        &self,
        names: &[String],
        mut callback: impl FnMut(Lookup) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut criteria = JavaHashMap::default();
        for name in names.iter().filter(|name| !name.is_empty()) {
            criteria.insert(name.clone(), ());
        }
        let criteria: Vec<&String> = criteria.iter().map(|(name, ())| name).collect();
        for request in criteria.chunks(ENTRIES_PER_PAGE) {
            let normalized = request
                .iter()
                .map(|name| Json::Text(name.to_lowercase()))
                .collect();
            let body = gson::to_string(&Json::Array(normalized), COMPACT);
            let mut failures = 0;
            loop {
                let fetched = self
                    .url(Service::Profiles, GET_MANY_BY_NAME)
                    .and_then(|url| self.http.post(&url, &body))
                    .and_then(|answer| {
                        answer.map_or(Ok(Vec::new()), |answer| names_and_ids(&answer))
                    });
                match fetched {
                    Ok(profiles) => {
                        let received: Vec<String> = profiles
                            .iter()
                            .map(|profile| profile.name.to_lowercase())
                            .collect();
                        for profile in profiles {
                            callback(Lookup::Found(profile))?;
                        }
                        for name in request
                            .iter()
                            .filter(|name| !received.contains(&name.to_lowercase()))
                        {
                            callback(Lookup::Missing((*name).clone()))?;
                        }
                        thread::sleep(PAGE_DELAY);
                        break;
                    }
                    Err(failure) => {
                        failures += 1;
                        if failures == MAX_FAILURES {
                            let exception = failure.authentication_exception();
                            for name in request {
                                callback(Lookup::Failed((*name).clone(), exception.clone()))?;
                            }
                            break;
                        }
                        thread::sleep(FAILURE_DELAY);
                    }
                }
            }
        }
        Ok(())
    }
}

fn name_and_id(body: &str) -> Result<Option<Profile>, Failure> {
    let malformed = || Failure::Json(format!("Failed to read value {body}"));
    let Value::Object(object) = serde_json::from_str(body).map_err(|_| malformed())? else {
        return Err(malformed());
    };
    Ok(profile_of(&object))
}

fn names_and_ids(body: &str) -> Result<Vec<Profile>, Failure> {
    let malformed = || Failure::Json(format!("Failed to read value {body}"));
    let Value::Array(elements) = serde_json::from_str(body).map_err(|_| malformed())? else {
        return Err(malformed());
    };
    elements
        .iter()
        .map(|element| {
            element
                .as_object()
                .and_then(profile_of)
                .ok_or_else(malformed)
        })
        .collect()
}

fn profile_of(object: &serde_json::Map<String, Value>) -> Option<Profile> {
    let (Some(Value::String(id)), Some(Value::String(name))) =
        (object.get("id"), object.get("name"))
    else {
        return None;
    };
    lenient_uuid(id).map(|id| Profile {
        id,
        name: name.clone(),
        properties: Vec::new(),
    })
}
