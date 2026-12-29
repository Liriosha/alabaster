use std::sync::atomic::Ordering;

use calcite_codec::json::{boolean as read_bool, int as read_int, string as read_string};

use super::{Answer, Call, boolean, integer, text};
use crate::game::Game;
use crate::management::decode::choice;

const DIFFICULTIES: [&str; 4] = ["peaceful", "easy", "normal", "hard"];
const GAME_MODES: [&str; 4] = ["survival", "creative", "adventure", "spectator"];
const PERMISSION_LEVELS: [&str; 5] = ["ALL", "MODERATORS", "GAMEMASTERS", "ADMINS", "OWNERS"];
const MAX_LEVEL: i32 = 4;

fn upper(names: &[&str], index: u8) -> String {
    names[usize::from(index)].to_uppercase()
}

impl Game {
    pub(super) fn answer_setting(&mut self, method: &str, call: &Call) -> Option<Answer> {
        let setting = method.strip_prefix("serversettings/")?;
        let (name, set) = match setting.strip_suffix("/set") {
            Some(name) => (name, true),
            None => (setting, false),
        };
        Some(if set {
            self.change_setting(name, call)
        } else {
            self.read_setting(name)
        })
    }

    fn read_setting(&self, name: &str) -> Answer {
        let properties = &self.shared.properties;
        match name {
            "autosave" => boolean(!self.no_save),
            "difficulty" => text(DIFFICULTIES[usize::from(self.shared.difficulty())]),
            "enforce_allowlist" => boolean(properties.enforce_whitelist),
            "use_allowlist" => boolean(properties.white_list),
            "max_players" => integer(properties.max_players),
            "pause_when_empty_seconds" => integer(properties.pause_when_empty_seconds),
            "player_idle_timeout" => integer(properties.player_idle_timeout),
            "allow_flight" => boolean(properties.allow_flight),
            "motd" => text(&properties.motd),
            "spawn_protection_radius" => integer(properties.spawn_protection),
            "force_game_mode" => boolean(properties.force_game_mode),
            "game_mode" => text(GAME_MODES[usize::from(properties.game_mode)]),
            "view_distance" => integer(properties.view_distance),
            "simulation_distance" => integer(properties.simulation_distance),
            "accept_transfers" => boolean(properties.accepts_transfers),
            "status_heartbeat_interval" => integer(properties.status_heartbeat_interval),
            "operator_user_permission_level" => integer(i32::from(properties.op_permission_level)),
            "hide_online_players" => boolean(properties.hide_online_players),
            "status_replies" => boolean(properties.enable_status),
            "entity_broadcast_range" => integer(properties.entity_broadcast_range_percentage),
            _ => Err(crate::management::Failure::Internal(None)),
        }
    }

    fn change_setting(&mut self, name: &str, call: &Call) -> Answer {
        match name {
            "difficulty" => {
                let difficulty = call.param(|input| choice(input, &DIFFICULTIES))? as u8;
                call.log(&format!(
                    "Update difficulty from '{}' to '{}'",
                    upper(&DIFFICULTIES, self.shared.difficulty()),
                    upper(&DIFFICULTIES, difficulty)
                ));
                self.shared.properties.set_difficulty(difficulty);
                self.force_difficulty();
            }
            "game_mode" => {
                let mode = call.param(|input| choice(input, &GAME_MODES))? as u8;
                call.log(&format!(
                    "Update game mode from '{}' to '{}'",
                    upper(&GAME_MODES, self.shared.properties.game_mode),
                    upper(&GAME_MODES, mode)
                ));
                self.shared.properties.set_game_mode(mode);
                self.shared.settings.default_game_mode = mode;
                self.enforce_game_type();
            }
            "motd" => {
                let motd = call.param(read_string)?.to_owned();
                call.log(&format!(
                    "Update MOTD from '{}' to '{motd}'",
                    self.shared.properties.motd
                ));
                self.shared.properties.set_motd(&motd);
            }
            "operator_user_permission_level" => {
                let level = call.param(read_int)?.clamp(0, MAX_LEVEL) as u8;
                let old =
                    PERMISSION_LEVELS[usize::from(self.shared.properties.op_permission_level)];
                call.log(&format!(
                    "Update operator user permission level from permission level: {old} to {}",
                    PERMISSION_LEVELS[usize::from(level)]
                ));
                self.shared.properties.set_op_permission_level(level);
            }
            "status_heartbeat_interval" => {
                let seconds = call.param(read_int)?;
                let scheduled = self
                    .shared
                    .notifier
                    .hub()
                    .is_some_and(|hub| hub.schedule_heartbeat(seconds));
                if scheduled {
                    self.shared
                        .properties
                        .set_status_heartbeat_interval(seconds);
                    call.log(&format!(
                        "Updated status heartbeat interval from {seconds} to {seconds}"
                    ));
                } else {
                    call.log(&format!("The heartbeat interval was not updated to the new value of {seconds} seconds as the json rpc server is null or a pre-existing heartbeat failed to get canceled"));
                }
            }
            _ => {
                if let Some(flag) = self.flag_setting(name) {
                    let value = call.param(read_bool)?;
                    call.log(&format!("Update {} from {} to {value}", flag.0, flag.1));
                    self.set_flag(name, value);
                } else {
                    let value = call.param(read_int)?;
                    let (label, old, unit) = self.number_setting(name);
                    call.log(&format!("Update {label} from {old}{unit} to {value}{unit}"));
                    self.set_number(name, value);
                }
            }
        }
        self.read_setting(name)
    }

    fn flag_setting(&self, name: &str) -> Option<(&'static str, bool)> {
        let properties = &self.shared.properties;
        Some(match name {
            "autosave" => ("autosave", !self.no_save),
            "enforce_allowlist" => ("enforce allowlist", properties.enforce_whitelist),
            "use_allowlist" => ("using allowlist", properties.white_list),
            "allow_flight" => ("allow flight", properties.allow_flight),
            "force_game_mode" => ("force game mode", properties.force_game_mode),
            "accept_transfers" => ("accepts transfers", properties.accepts_transfers),
            "hide_online_players" => ("hides online players", properties.hide_online_players),
            "status_replies" => ("replies to status", properties.enable_status),
            _ => return None,
        })
    }

    fn set_flag(&mut self, name: &str, value: bool) {
        let properties = &mut self.shared.properties;
        match name {
            "autosave" => self.no_save = !value,
            "enforce_allowlist" => {
                properties.set_enforce_whitelist(value);
                self.kick_unlisted_players();
            }
            "use_allowlist" => {
                properties.set_white_list(value);
                self.kick_unlisted_players();
            }
            "allow_flight" => properties.set_allow_flight(value),
            "force_game_mode" => {
                properties.set_force_game_mode(value);
                self.enforce_game_type();
            }
            "accept_transfers" => {
                properties.set_accepts_transfers(value);
                self.shared
                    .live
                    .accepts_transfers
                    .store(value, Ordering::Relaxed);
            }
            "hide_online_players" => properties.set_hide_online_players(value),
            _ => {
                properties.set_enable_status(value);
                self.shared
                    .live
                    .replies_to_status
                    .store(value, Ordering::Relaxed);
            }
        }
    }

    fn number_setting(&self, name: &str) -> (&'static str, i32, &'static str) {
        let properties = &self.shared.properties;
        match name {
            "max_players" => ("max players", properties.max_players, ""),
            "pause_when_empty_seconds" => (
                "pause when empty",
                properties.pause_when_empty_seconds,
                " seconds",
            ),
            "player_idle_timeout" => (
                "player idle timeout",
                properties.player_idle_timeout,
                " minutes",
            ),
            "spawn_protection_radius" => {
                ("spawn protection radius", properties.spawn_protection, "")
            }
            "view_distance" => ("view distance", properties.view_distance, ""),
            "simulation_distance" => ("simulation distance", properties.simulation_distance, ""),
            _ => (
                "entity broadcast range percentage",
                properties.entity_broadcast_range_percentage,
                "%",
            ),
        }
    }

    fn set_number(&mut self, name: &str, value: i32) {
        let properties = &mut self.shared.properties;
        match name {
            "max_players" => {
                properties.set_max_players(value);
                self.shared.players.set_max_players(value);
            }
            "pause_when_empty_seconds" => properties.set_pause_when_empty_seconds(value),
            "player_idle_timeout" => properties.set_player_idle_timeout(value),
            "spawn_protection_radius" => properties.set_spawn_protection(value),
            "view_distance" => {
                properties.set_view_distance(value);
                self.set_view_distance(value);
            }
            "simulation_distance" => {
                properties.set_simulation_distance(value);
                self.set_simulation_distance(value);
            }
            _ => properties.set_entity_broadcast_range_percentage(value),
        }
    }

    fn force_difficulty(&mut self) {
        self.change_difficulty(self.shared.properties.difficulty);
    }
}
