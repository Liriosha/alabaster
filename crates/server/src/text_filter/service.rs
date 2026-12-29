use std::io::ErrorKind;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use calcite_data::VERSION_NAME;
use calcite_java::base64;
use calcite_java::gson::push_string;
use calcite_java::json::{JsonElement, gson_type, parse_lenient};
use calcite_java::uuid::uuid_to_string;
use calcite_protocol::play::FilterMask;
use ureq::Agent;

use super::FilteredText;
use super::config::{Legacy, java_int, member};
use super::pool::{Pool, Stream};
use crate::log;
use crate::messages::{Event, EventSender};
use crate::services::{agent, thread_name};

const CONNECT_TIMEOUT: Duration = Duration::from_millis(15000);
const READ_TIMEOUT: Duration = Duration::from_millis(2000);
const NO_CONTENT: u16 = 204;
const SUCCESSES: std::ops::Range<u16> = 200..300;
const NEVER_IGNORE: i32 = -1;
const IGNORE_FULLY_FILTERED: i32 = 0;
const ANY_LANGUAGE: &str = "*";
const REQUEST_FAILED: &str = "net.minecraft.server.network.ServerTextFilter$RequestFailedException";
const SYNTAX: &str = "com.google.gson.JsonSyntaxException";

pub struct TextFilter(Arc<Service>);

struct Service {
    settings: Legacy,
    authorization: String,
    agent: Agent,
    pool: Arc<Pool>,
    events: EventSender,
}

pub struct PlayerFilter {
    service: Arc<Service>,
    id: String,
    name: String,
    stream: Arc<Stream>,
}

enum Value<'a> {
    Text(&'a str),
    Int(i32),
}

impl TextFilter {
    pub fn new(settings: Legacy, events: EventSender) -> TextFilter {
        TextFilter(Arc::new(Service {
            authorization: format!("Basic {}", base64::encode(settings.api_key.as_bytes())),
            agent: agent(CONNECT_TIMEOUT, READ_TIMEOUT),
            pool: Arc::new(Pool::new(settings.max_concurrent_requests)),
            settings,
            events,
        }))
    }

    pub fn context(&self, id: u128, name: &str) -> PlayerFilter {
        PlayerFilter {
            service: Arc::clone(&self.0),
            id: uuid_to_string(id),
            name: name.to_owned(),
            stream: Arc::default(),
        }
    }
}

impl PlayerFilter {
    pub fn join(&self) {
        self.join_or_leave(self.service.settings.join_url.clone());
    }

    pub fn leave(&self) {
        self.join_or_leave(self.service.settings.leave_url.clone());
    }

    fn join_or_leave(&self, url: String) {
        let service = Arc::clone(&self.service);
        let (id, name) = (self.id.clone(), self.name.clone());
        self.stream.schedule(
            &self.service.pool,
            Box::new(move || {
                let settings = &service.settings;
                let body = object(&[
                    ("server", Value::Text(&settings.server_id)),
                    ("room", Value::Text(&settings.room_id)),
                    ("user_id", Value::Text(&id)),
                    ("user_display_name", Value::Text(&name)),
                ]);
                if let Err(exception) = service.post(&url, body) {
                    log::warn_from(
                        &thread_name(),
                        &format!("Failed to send join/leave packet to {url} for player GameProfile[id={id}, name={name}, properties={{}}]\n{exception}"),
                    );
                }
            }),
        );
    }

    pub fn process(&self, ticket: u64, messages: Vec<String>) -> Option<Vec<FilteredText>> {
        let Some(last) = messages.iter().rposition(|message| !message.is_empty()) else {
            return Some(
                messages
                    .into_iter()
                    .map(FilteredText::pass_through)
                    .collect(),
            );
        };
        let results = Arc::new(Mutex::new(vec![
            FilteredText::pass_through(String::new());
            messages.len()
        ]));
        for (index, message) in messages
            .into_iter()
            .enumerate()
            .filter(|(_, message)| !message.is_empty())
        {
            let service = Arc::clone(&self.service);
            let results = Arc::clone(&results);
            let (id, name) = (self.id.clone(), self.name.clone());
            self.stream.schedule(
                &self.service.pool,
                Box::new(move || {
                    let filtered = service.filter(&id, &name, message);
                    let mut results = results.lock().expect("one request runs at a time");
                    results[index] = filtered;
                    if index == last {
                        let _ = service.events.send(Event::TextFiltered {
                            ticket,
                            texts: std::mem::take(&mut *results),
                        });
                    }
                }),
            );
        }
        None
    }
}

impl Service {
    fn filter(&self, id: &str, name: &str, message: String) -> FilteredText {
        let settings = &self.settings;
        let rule = settings.rule_id.to_string();
        let body = if settings.legacy_chat {
            object(&[
                ("rule", Value::Int(settings.rule_id)),
                ("server", Value::Text(&settings.server_id)),
                ("room", Value::Text(&settings.room_id)),
                ("player", Value::Text(id)),
                ("player_display_name", Value::Text(name)),
                ("text", Value::Text(&message)),
                ("language", Value::Text(ANY_LANGUAGE)),
            ])
        } else {
            object(&[
                ("rule_id", Value::Text(&rule)),
                ("category", Value::Text(&settings.server_id)),
                ("subcategory", Value::Text(&settings.room_id)),
                ("user_id", Value::Text(id)),
                ("user_display_name", Value::Text(name)),
                ("text", Value::Text(&message)),
                ("language", Value::Text(ANY_LANGUAGE)),
            ])
        };
        let mask = self
            .post(&settings.chat_url, body)
            .and_then(|(status, text)| {
                let result = if status == NO_CONTENT {
                    Vec::new()
                } else {
                    response_object(&text)?
                };
                self.mask(&message, &result)
            });
        match mask {
            Ok(mask) => FilteredText { raw: message, mask },
            Err(exception) => {
                log::warn_from(
                    &thread_name(),
                    &format!("Failed to validate message '{message}'\n{exception}"),
                );
                FilteredText::fully_filtered(message)
            }
        }
    }

    fn post(&self, url: &str, body: String) -> Result<(u16, String), String> {
        let mut response = self
            .agent
            .post(url)
            .header("Content-Type", "application/json; charset=utf-8")
            .header("Accept", "application/json")
            .header("User-Agent", format!("Minecraft server{VERSION_NAME}"))
            .header("Authorization", &self.authorization)
            .send(body)
            .map_err(exception)?;
        let status = response.status();
        if !SUCCESSES.contains(&status.as_u16()) {
            return Err(format!(
                "{REQUEST_FAILED}: {} {}",
                status.as_u16(),
                status.canonical_reason().unwrap_or("null")
            ));
        }
        let text = response.body_mut().read_to_string().map_err(exception)?;
        Ok((status.as_u16(), text))
    }

    fn mask(&self, message: &str, result: &[(String, JsonElement)]) -> Result<FilterMask, String> {
        let passes = match member(result, "response") {
            None => false,
            Some(JsonElement::Bool(flag)) => *flag,
            Some(JsonElement::String(text)) => text.eq_ignore_ascii_case("true"),
            Some(JsonElement::Number(_)) => false,
            Some(other) => {
                return Err(format!(
                    "{SYNTAX}: Expected response to be a Boolean, was {}",
                    gson_type(other)
                ));
            }
        };
        if passes {
            return Ok(FilterMask::PassThrough);
        }
        match member(result, "hashed") {
            None => return Ok(FilterMask::FullyFiltered),
            Some(JsonElement::String(_) | JsonElement::Number(_) | JsonElement::Bool(_)) => {}
            Some(other) => {
                return Err(format!(
                    "{SYNTAX}: Expected hashed to be a string, was {}",
                    gson_type(other)
                ));
            }
        }
        let removed = match member(result, "hashes") {
            None => {
                return Err(format!(
                    "{SYNTAX}: Missing hashes, expected to find a JsonArray"
                ));
            }
            Some(JsonElement::Array(removed)) => removed,
            Some(other) => {
                return Err(format!(
                    "{SYNTAX}: Expected hashes to be a JsonArray, was {}",
                    gson_type(other)
                ));
            }
        };
        if removed.is_empty() {
            return Ok(FilterMask::PassThrough);
        }
        let length = message.encode_utf16().count();
        let ignored = match self.settings.hashes_to_drop {
            NEVER_IGNORE => false,
            IGNORE_FULLY_FILTERED => length == removed.len(),
            threshold => removed.len() >= usize::try_from(threshold).unwrap_or(0),
        };
        if ignored {
            return Ok(FilterMask::FullyFiltered);
        }
        let indices = removed
            .iter()
            .map(index)
            .collect::<Result<Vec<usize>, String>>()?;
        Ok(FilterMask::of(&indices))
    }
}

fn index(element: &JsonElement) -> Result<usize, String> {
    let value = match element {
        JsonElement::Number(_) => java_int(element),
        JsonElement::String(text) => text.parse().map_err(|_| {
            format!("java.lang.NumberFormatException: For input string: \"{text}\"")
        })?,
        other => {
            return Err(format!(
                "java.lang.UnsupportedOperationException: {}",
                gson_type(other)
            ));
        }
    };
    usize::try_from(value)
        .map_err(|_| format!("java.lang.IndexOutOfBoundsException: bitIndex < 0: {value}"))
}

fn response_object(text: &str) -> Result<Vec<(String, JsonElement)>, String> {
    match parse_lenient(text) {
        Ok(JsonElement::Object(members)) => Ok(members),
        Ok(other) => Err(format!(
            "java.lang.IllegalStateException: Not a JSON Object: {other}"
        )),
        Err(error) => Err(format!(
            "{}\nCaused by: {}",
            error.syntax_exception(),
            error.cause()
        )),
    }
}

fn object(members: &[(&str, Value)]) -> String {
    let mut out = String::from("{");
    for (position, (name, value)) in members.iter().enumerate() {
        if position > 0 {
            out.push(',');
        }
        push_string(&mut out, name, false);
        out.push(':');
        match value {
            Value::Text(text) => push_string(&mut out, text, false),
            Value::Int(number) => out.push_str(&number.to_string()),
        }
    }
    out.push('}');
    out
}

fn exception(error: ureq::Error) -> String {
    match error {
        ureq::Error::Timeout(_) => "java.net.SocketTimeoutException: Read timed out".to_owned(),
        ureq::Error::Io(error) if error.kind() == ErrorKind::ConnectionRefused => {
            "java.net.ConnectException: Connection refused".to_owned()
        }
        other => format!("java.io.IOException: {other}"),
    }
}
