use calcite_java::date::JavaInstant;
use calcite_java::json::JsonElement;
use calcite_java::{hash_map_order, is_inet_address, string_hash, uuid_hash};
use jiff::Timestamp;

use super::{Answer, Call, name_and_id};
use crate::game::{Game, translatable};
use crate::management::decode::{self, IpBanRequest};
use crate::management::dto;
use crate::messages::Profile;
use crate::players::BanDetails;

const BAN_SOURCE: &str = "Management server";
const BANNED: &str = "multiplayer.disconnect.banned";
const IP_BANNED: &str = "multiplayer.disconnect.ip_banned";

#[derive(Clone, PartialEq)]
struct Ban {
    user: Profile,
    reason: Option<String>,
    source: String,
    expires: Option<JavaInstant>,
}

#[derive(Clone, PartialEq)]
struct IpBan {
    ip: String,
    reason: Option<String>,
    source: String,
    expires: Option<JavaInstant>,
}

fn hash_set<T: PartialEq>(items: Vec<T>, hash: impl Fn(&T) -> i32) -> Vec<T> {
    let mut unique: Vec<T> = Vec::new();
    for item in items {
        if !unique.contains(&item) {
            unique.push(item);
        }
    }
    let hashes: Vec<i32> = unique.iter().map(&hash).collect();
    let mut slots: Vec<Option<T>> = unique.into_iter().map(Some).collect();
    hash_map_order(&hashes)
        .into_iter()
        .filter_map(|index| slots[index].take())
        .collect()
}

fn user_hash(user: &Profile) -> i32 {
    uuid_hash(user.id)
        .wrapping_mul(31)
        .wrapping_add(string_hash(&user.name))
}

fn instant_hash(time: Option<JavaInstant>) -> i32 {
    time.map_or(0, JavaInstant::java_hash)
}

fn tail_hash(head: i32, reason: Option<&str>, source: &str, expires: Option<JavaInstant>) -> i32 {
    let reason = reason.map_or(0, string_hash);
    [reason, string_hash(source), instant_hash(expires)]
        .into_iter()
        .fold(head, |hash, part| hash.wrapping_mul(31).wrapping_add(part))
}

fn ban_hash(ban: &Ban) -> i32 {
    tail_hash(
        user_hash(&ban.user),
        ban.reason.as_deref(),
        &ban.source,
        ban.expires,
    )
}

fn ip_ban_hash(ban: &IpBan) -> i32 {
    tail_hash(
        string_hash(&ban.ip),
        ban.reason.as_deref(),
        &ban.source,
        ban.expires,
    )
}

fn valid_ip(ip: &str) -> bool {
    is_inet_address(ip)
}

fn millis(time: Option<Timestamp>) -> Option<JavaInstant> {
    time.map(|time| JavaInstant::of(time).truncated_to_millis())
}

impl Game {
    pub(super) fn answer_list_method(&mut self, method: &str, call: &Call) -> Option<Answer> {
        Some(match method {
            "allowlist" => Ok(self.allowlist_json()),
            "allowlist/add" => self.allowlist_add(call),
            "allowlist/remove" => self.allowlist_remove(call),
            "allowlist/set" => self.allowlist_set(call),
            "allowlist/clear" => {
                call.log("Clear allowlist");
                self.shared.players.clear_whitelist();
                Ok(self.allowlist_json())
            }
            "bans" => Ok(self.bans_json()),
            "bans/add" => self.bans_add(call),
            "bans/remove" => self.bans_remove(call),
            "bans/set" => self.bans_set(call),
            "bans/clear" => {
                self.shared.players.clear_bans();
                Ok(self.bans_json())
            }
            "ip_bans" => Ok(self.ip_bans_json()),
            "ip_bans/add" => self.ip_bans_add(call),
            "ip_bans/remove" => self.ip_bans_remove(call),
            "ip_bans/set" => self.ip_bans_set(call),
            "ip_bans/clear" => {
                call.log("Clear ip ban list");
                self.shared.players.clear_ip_bans();
                Ok(self.ip_bans_json())
            }
            _ => return self.answer_operator_method(method, call),
        })
    }

    fn allowlist_json(&self) -> JsonElement {
        let users = self.shared.players.whitelist_entries();
        JsonElement::Array(
            users
                .iter()
                .map(|user| dto::player(user.id, &user.name))
                .collect(),
        )
    }

    fn allow(&mut self, call: &Call, user: &Profile) {
        call.log(&format!("Add player '{}' to allowlist", name_and_id(user)));
        self.shared.players.add_to_whitelist(user);
    }

    fn disallow(&mut self, call: &Call, user: &Profile) {
        call.log(&format!(
            "Remove player '{}' from allowlist",
            name_and_id(user)
        ));
        self.shared.players.remove_from_whitelist(user);
    }

    fn kick_unlisted(&mut self, call: &Call) {
        call.log("Kick unlisted players");
        self.kick_unlisted_players();
    }

    fn allowlist_add(&mut self, call: &Call) -> Answer {
        let players = call.param(decode::players)?;
        for user in self.lookup_users(&players) {
            self.allow(call, &user);
        }
        Ok(self.allowlist_json())
    }

    fn allowlist_remove(&mut self, call: &Call) -> Answer {
        let players = call.param(decode::players)?;
        for user in self.lookup_users(&players) {
            self.disallow(call, &user);
        }
        self.kick_unlisted(call);
        Ok(self.allowlist_json())
    }

    fn allowlist_set(&mut self, call: &Call) -> Answer {
        let players = call.param(decode::players)?;
        let wanted = hash_set(self.lookup_users(&players), user_hash);
        let current = hash_set(self.shared.players.whitelist_entries(), user_hash);
        for user in current.iter().filter(|user| !wanted.contains(user)) {
            self.disallow(call, user);
        }
        for user in wanted.iter().filter(|user| !current.contains(user)) {
            self.allow(call, user);
        }
        self.kick_unlisted(call);
        Ok(self.allowlist_json())
    }

    fn current_bans(&self) -> Vec<Ban> {
        self.shared
            .players
            .user_ban_entries()
            .into_iter()
            .map(|entry| Ban {
                user: entry.user.clone(),
                reason: entry.details.reason.clone(),
                source: entry.details.source.clone(),
                expires: entry.details.expires.map(JavaInstant::of_date),
            })
            .collect()
    }

    fn bans_json(&self) -> JsonElement {
        let bans = self.current_bans();
        JsonElement::Array(
            bans.iter()
                .map(|ban| {
                    dto::user_ban(
                        ban.user.id,
                        &ban.user.name,
                        &dto_ban(ban.reason.as_deref(), &ban.source, ban.expires),
                    )
                })
                .collect(),
        )
    }

    fn add_ban(&mut self, call: &Call, ban: Ban) {
        let reason = ban
            .reason
            .clone()
            .unwrap_or_else(|| "Banned by an operator.".to_owned());
        call.log(&format!(
            "Add player 'literal{{{}}}' to banlist. Reason: '{reason}'",
            ban.user.name
        ));
        let details = BanDetails::timed(
            ban.source.clone(),
            ban.reason.clone(),
            ban.expires.map(JavaInstant::date),
        );
        self.shared.players.ban(&ban.user, details);
        if let Some(connection) = self.connection_of(ban.user.id) {
            self.disconnect(connection, translatable(BANNED));
        }
    }

    fn requested_bans(&mut self, call: &Call) -> Result<Vec<Ban>, crate::management::Failure> {
        let requests = call.param(|input| calcite_codec::json::list(input, decode::ban))?;
        Ok(requests
            .into_iter()
            .filter_map(|request| {
                let user = self.lookup_user(&request.player)?;
                Some(Ban {
                    user,
                    reason: request.reason,
                    source: request.source.unwrap_or_else(|| BAN_SOURCE.to_owned()),
                    expires: request.expires.map(JavaInstant::of),
                })
            })
            .collect())
    }

    fn bans_add(&mut self, call: &Call) -> Answer {
        for ban in self.requested_bans(call)? {
            self.add_ban(call, ban);
        }
        Ok(self.bans_json())
    }

    fn bans_remove(&mut self, call: &Call) -> Answer {
        let players = call.param(decode::players)?;
        for user in self.lookup_users(&players) {
            call.log(&format!(
                "Remove player '{}' from banlist",
                name_and_id(&user)
            ));
            self.shared.players.pardon(&user);
        }
        Ok(self.bans_json())
    }

    fn bans_set(&mut self, call: &Call) -> Answer {
        let wanted = hash_set(self.requested_bans(call)?, ban_hash);
        let current = hash_set(self.current_bans(), ban_hash);
        for ban in current.iter().filter(|ban| !wanted.contains(ban)) {
            call.log(&format!(
                "Remove player '{}' from banlist",
                name_and_id(&ban.user)
            ));
            self.shared.players.pardon(&ban.user);
        }
        for ban in wanted.iter().filter(|ban| !current.contains(ban)) {
            self.add_ban(call, ban.clone());
        }
        Ok(self.bans_json())
    }

    fn current_ip_bans(&self) -> Vec<IpBan> {
        self.shared
            .players
            .ip_ban_entries()
            .into_iter()
            .map(|(ip, details)| IpBan {
                ip: ip.to_owned(),
                reason: details.reason.clone(),
                source: details.source.clone(),
                expires: details.expires.map(JavaInstant::of_date),
            })
            .collect()
    }

    fn ip_bans_json(&self) -> JsonElement {
        let bans = self.current_ip_bans();
        JsonElement::Array(
            bans.iter()
                .map(|ban| {
                    dto::ip_ban(
                        &ban.ip,
                        &dto_ban(ban.reason.as_deref(), &ban.source, ban.expires),
                    )
                })
                .collect(),
        )
    }

    fn add_ip_ban(&mut self, call: &Call, ban: &IpBan) {
        call.log(&format!("Add ip '{}' to ban list", ban.ip));
        let details = BanDetails::timed(
            ban.source.clone(),
            ban.reason.clone(),
            ban.expires.map(JavaInstant::date),
        );
        self.shared.players.ban_ip(&ban.ip, details);
    }

    fn kick_address(&mut self, ip: &str) {
        let targets: Vec<_> = self
            .in_game()
            .filter(|(id, _)| crate::log::host_address(self.peers[id].address.ip()) == ip)
            .map(|(id, _)| id)
            .collect();
        for target in targets {
            self.disconnect(target, translatable(IP_BANNED));
        }
    }

    fn ip_bans_add(&mut self, call: &Call) -> Answer {
        let requests =
            call.param(|input| calcite_codec::json::list(input, decode::incoming_ip_ban))?;
        for request in requests {
            let source = request.source.unwrap_or_else(|| BAN_SOURCE.to_owned());
            let ip = match request.ip.filter(|ip| valid_ip(ip)) {
                Some(ip) => Some(ip),
                None => request
                    .player
                    .as_ref()
                    .and_then(|player| self.online_player(player))
                    .map(|id| crate::log::host_address(self.peers[&id].address.ip())),
            };
            if let Some(ip) = ip {
                let ban = IpBan {
                    ip,
                    reason: request.reason,
                    source,
                    expires: millis(request.expires),
                };
                self.add_ip_ban(call, &ban);
                self.kick_address(&ban.ip);
            }
        }
        Ok(self.ip_bans_json())
    }

    fn ip_bans_remove(&mut self, call: &Call) -> Answer {
        let ips = call.param(|input| calcite_codec::json::list(input, decode::text))?;
        for ip in ips {
            call.log(&format!("Remove ip '{ip}' from ban list"));
            self.shared.players.pardon_ip(&ip);
        }
        Ok(self.ip_bans_json())
    }

    fn ip_bans_set(&mut self, call: &Call) -> Answer {
        let requests: Vec<IpBanRequest> =
            call.param(|input| calcite_codec::json::list(input, decode::ip_ban))?;
        let wanted: Vec<IpBan> = requests
            .into_iter()
            .filter(|request| valid_ip(&request.ip))
            .map(|request| IpBan {
                ip: request.ip,
                reason: request.reason,
                source: request.source.unwrap_or_else(|| BAN_SOURCE.to_owned()),
                expires: request.expires.map(JavaInstant::of),
            })
            .collect();
        let wanted = hash_set(wanted, ip_ban_hash);
        let current = hash_set(self.current_ip_bans(), ip_ban_hash);
        for ban in current.iter().filter(|ban| !wanted.contains(ban)) {
            call.log(&format!("Remove ip '{}' from ban list", ban.ip));
            self.shared.players.pardon_ip(&ban.ip);
        }
        let added: Vec<&IpBan> = wanted.iter().filter(|ban| !current.contains(ban)).collect();
        for ban in &added {
            self.add_ip_ban(call, ban);
        }
        for ban in added {
            self.kick_address(&ban.ip);
        }
        Ok(self.ip_bans_json())
    }
}

fn dto_ban<'a>(
    reason: Option<&'a str>,
    source: &'a str,
    expires: Option<JavaInstant>,
) -> dto::Ban<'a> {
    dto::Ban {
        reason,
        source,
        expires,
    }
}
