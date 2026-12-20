mod lists;
mod operators;
mod settings;
mod state;

use std::sync::Arc;

use calcite_codec::DataResult;
use calcite_java::json::JsonElement;

use super::Game;
use crate::log;
use crate::management::decode::{PlayerRef, finish};
use crate::management::{Failure, ManagementRequest, dto};
use crate::messages::{ConnectionId, Profile};

const FETCH_THREADS: &str = "Download-";

type Answer = Result<JsonElement, Failure>;

pub(super) struct Call<'a> {
    client: u32,
    param: Option<&'a JsonElement>,
}

impl Call<'_> {
    fn log(&self, message: &str) {
        log::info(&format!("RPC Connection #{}: {message}", self.client));
    }

    fn param<'p, T>(
        &'p self,
        decode: impl FnOnce(&'p JsonElement) -> DataResult<'p, T>,
    ) -> Result<T, Failure> {
        let param = self.param.unwrap_or(&JsonElement::Null);
        finish(decode(param)).map_err(Failure::InvalidParams)
    }
}

impl Game {
    pub(super) fn run_management(&mut self, request: ManagementRequest) {
        let call = Call {
            client: request.client,
            param: request.param.as_ref(),
        };
        let answer = self.answer_management(&request.method.name, &call);
        let _ = request.reply.send(answer);
    }

    fn answer_management(&mut self, method: &str, call: &Call) -> Answer {
        if let Some(answer) = self.answer_list_method(method, call) {
            return answer;
        }
        if let Some(answer) = self.answer_setting(method, call) {
            return answer;
        }
        self.answer_state_method(method, call)
            .unwrap_or(Err(Failure::Internal(None)))
    }

    fn online_players(&self) -> Vec<(u128, String)> {
        self.in_game()
            .map(|(_, player)| (player.profile.id, player.profile.name.clone()))
            .collect()
    }

    fn players_json(&self) -> JsonElement {
        let online = self.online_players();
        let list: Vec<(u128, &str)> = online
            .iter()
            .map(|(id, name)| (*id, name.as_str()))
            .collect();
        dto::players(&list)
    }

    pub(super) fn publish_management_status(&self) {
        let Some(hub) = self.shared.notifier.hub() else {
            return;
        };
        let online = self.online_players();
        let list: Vec<(u128, &str)> = online
            .iter()
            .map(|(id, name)| (*id, name.as_str()))
            .collect();
        hub.publish_status(dto::server_state(self.shared.ready, &list));
    }

    fn connection_of(&self, id: u128) -> Option<ConnectionId> {
        self.in_game()
            .find(|(_, player)| player.profile.id == id)
            .map(|(connection, _)| connection)
    }

    fn connection_named(&self, name: &str) -> Option<ConnectionId> {
        self.in_game()
            .find(|(_, player)| player.profile.name.eq_ignore_ascii_case(name))
            .map(|(connection, _)| connection)
    }

    fn online_player(&self, player: &PlayerRef) -> Option<ConnectionId> {
        match (&player.id, &player.name) {
            (Some(id), _) => self.connection_of(*id),
            (None, Some(name)) => self.connection_named(name),
            (None, None) => None,
        }
    }

    fn lookup_user(&mut self, player: &PlayerRef) -> Option<Profile> {
        self.lookup_users(std::slice::from_ref(player)).pop()
    }

    fn fetch_user(&mut self, player: &PlayerRef) -> Option<Profile> {
        if let Some(id) = player.id {
            let services = Arc::clone(&self.shared.services);
            return services.fetch_profile(id).map(|profile| Profile {
                id: profile.id,
                name: profile.name,
                properties: Vec::new(),
            });
        }
        self.lookup_name(player.name.as_ref()?)
    }

    fn lookup_users(&mut self, players: &[PlayerRef]) -> Vec<Profile> {
        let mut fetches = 0;
        players
            .iter()
            .filter_map(|player| {
                if let Some(cached) = player.id.and_then(|id| self.shared.user_cache.by_id(id)) {
                    return Some(cached);
                }
                let asks_services = match (&player.id, &player.name) {
                    (Some(_), _) => true,
                    (None, Some(name)) => !self.shared.user_cache.holds(name),
                    (None, None) => return None,
                };
                fetches += usize::from(asks_services);
                crate::services::standing_in_for(
                    format!("{FETCH_THREADS}{}", fetches.max(1)),
                    || self.fetch_user(player),
                )
            })
            .collect()
    }
}

fn boolean(value: bool) -> Answer {
    Ok(JsonElement::Bool(value))
}

fn integer(value: i32) -> Answer {
    Ok(dto::integer(value))
}

fn text(value: &str) -> Answer {
    Ok(JsonElement::String(value.to_owned()))
}

fn name_and_id(profile: &Profile) -> String {
    format!(
        "NameAndId[id={}, name={}]",
        calcite_java::uuid::uuid_to_string(profile.id),
        profile.name
    )
}
