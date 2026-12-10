use calcite_java::date::{JavaDate, JavaInstant};
use calcite_java::json::JsonElement;
use calcite_java::uuid::uuid_to_string;

use super::entries::{BanDetails, IpBan, Op, UserBan};
use super::{PlayerLists, name_and_id_of};
use crate::management::{Notifier, dto};
use crate::messages::Profile;

pub struct OpEntry {
    pub user: Profile,
    pub level: u8,
    pub bypasses_player_limit: bool,
}

pub struct UserBanEntry<'a> {
    pub user: &'a Profile,
    pub details: &'a BanDetails,
}

fn ban_json(details: &BanDetails) -> dto::Ban<'_> {
    dto::Ban {
        reason: details.reason.as_deref(),
        source: &details.source,
        expires: details.expires.map(JavaInstant::of_date),
    }
}

fn op_json(op: &Op) -> JsonElement {
    dto::operator(
        op.user().id,
        &op.user().name,
        op.level(),
        op.bypasses_player_limit,
    )
}

impl PlayerLists {
    pub fn set_notifier(&mut self, notifier: Notifier) {
        self.notifier = notifier;
    }

    pub fn set_max_players(&mut self, max: i32) {
        self.max_players = max;
    }

    pub fn op(&mut self, user: &Profile, level: u8) {
        self.op_with(user, level, None);
    }

    pub fn op_with(&mut self, user: &Profile, level: u8, bypasses: Option<bool>) {
        let key = uuid_to_string(user.id);
        let bypasses = bypasses.unwrap_or_else(|| {
            self.ops
                .get(&key)
                .is_some_and(|op| op.bypasses_player_limit)
        });
        let op = Op::new(name_and_id_of(user), level, bypasses);
        let notice = op_json(&op);
        self.ops.add(key, op);
        self.notifier.notify("operators/added", Some(notice));
    }

    pub fn deop(&mut self, id: u128) -> bool {
        let key = uuid_to_string(id);
        let notice = self.ops.get(&key).map(op_json);
        if !self.ops.remove(&key) {
            return false;
        }
        if let Some(notice) = notice {
            self.notifier.notify("operators/removed", Some(notice));
        }
        true
    }

    pub fn clear_ops(&mut self) {
        for (_, op) in self.ops.entries() {
            self.notifier.notify("operators/removed", Some(op_json(op)));
        }
        self.ops.clear();
    }

    pub fn op_entries(&self) -> Vec<OpEntry> {
        self.ops
            .entries()
            .into_iter()
            .map(|(_, op)| OpEntry {
                user: op.user().clone(),
                level: op.level(),
                bypasses_player_limit: op.bypasses_player_limit,
            })
            .collect()
    }

    pub fn ban(&mut self, user: &Profile, details: BanDetails) -> bool {
        let key = uuid_to_string(user.id);
        let user = name_and_id_of(user);
        if self
            .bans
            .get(&key)
            .is_some_and(|known| known.user == user && known.details.same_ban(&details))
        {
            return false;
        }
        let notice = dto::user_ban(user.id, &user.name, &ban_json(&details));
        self.bans.add(key, UserBan { user, details });
        self.notifier.notify("bans/added", Some(notice));
        true
    }

    pub fn pardon(&mut self, user: &Profile) -> bool {
        if !self.bans.remove(&uuid_to_string(user.id)) {
            return false;
        }
        self.notifier
            .notify("bans/removed", Some(dto::player(user.id, &user.name)));
        true
    }

    pub fn clear_bans(&mut self) {
        for (_, ban) in self.bans.entries() {
            self.notifier.notify(
                "bans/removed",
                Some(dto::player(ban.user.id, &ban.user.name)),
            );
        }
        self.bans.clear();
    }

    pub fn user_ban_entries(&self) -> Vec<UserBanEntry<'_>> {
        self.bans
            .entries()
            .into_iter()
            .map(|(_, ban)| UserBanEntry {
                user: &ban.user,
                details: &ban.details,
            })
            .collect()
    }

    pub fn ban_ip(&mut self, ip: &str, details: BanDetails) -> bool {
        if self
            .ip_bans
            .get(ip)
            .is_some_and(|known| known.details.same_ban(&details))
        {
            return false;
        }
        let notice = dto::ip_ban(ip, &ban_json(&details));
        self.ip_bans.add(ip.to_owned(), IpBan { details });
        self.notifier.notify("ip_bans/added", Some(notice));
        true
    }

    pub fn pardon_ip(&mut self, ip: &str) -> bool {
        if !self.ip_bans.remove(ip) {
            return false;
        }
        self.notifier
            .notify("ip_bans/removed", Some(JsonElement::String(ip.to_owned())));
        true
    }

    pub fn clear_ip_bans(&mut self) {
        for (ip, _) in self.ip_bans.entries() {
            self.notifier
                .notify("ip_bans/removed", Some(JsonElement::String(ip.to_owned())));
        }
        self.ip_bans.clear();
    }

    pub fn ip_ban_entries(&self) -> Vec<(&str, &BanDetails)> {
        self.ip_bans
            .entries()
            .into_iter()
            .map(|(ip, ban)| (ip, &ban.details))
            .collect()
    }

    pub fn add_to_whitelist(&mut self, user: &Profile) {
        let user = name_and_id_of(user);
        let notice = dto::player(user.id, &user.name);
        self.whitelist.add(uuid_to_string(user.id), user);
        self.notifier.notify("allowlist/added", Some(notice));
    }

    pub fn remove_from_whitelist(&mut self, user: &Profile) -> bool {
        if !self.whitelist.remove(&uuid_to_string(user.id)) {
            return false;
        }
        self.notifier
            .notify("allowlist/removed", Some(dto::player(user.id, &user.name)));
        true
    }

    pub fn clear_whitelist(&mut self) {
        for (_, user) in self.whitelist.entries() {
            self.notifier
                .notify("allowlist/removed", Some(dto::player(user.id, &user.name)));
        }
        self.whitelist.clear();
    }

    pub fn whitelist_entries(&self) -> Vec<Profile> {
        self.whitelist
            .entries()
            .into_iter()
            .map(|(_, user)| user.clone())
            .collect()
    }
}

impl BanDetails {
    pub fn timed(source: String, reason: Option<String>, expires: Option<JavaDate>) -> BanDetails {
        let mut details = BanDetails::new(source, reason);
        details.expires = expires;
        details
    }
}
