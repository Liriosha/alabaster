use std::fs;
use std::io;
use std::path::Path;
use std::thread;
use std::time::Duration;

use calcite_java::JavaHashMap;
use calcite_java::date::JavaDate;

use super::entries::ban_list_dates;
use calcite_java::uuid::uuid_to_string;

use super::entries::{BanDetails, IpBan, Op, UserBan};
use super::stored::{self, Entry, LoadError, StoredList};
use super::{
    BANNED_IPS, BANNED_PLAYERS, OPS, UserCache, WHITELIST, name_and_id_of, parse_whitelisted,
};
use crate::log;
use crate::messages::Profile;
use crate::services::{Lookup, Services};

const OLD_USER_BANS: &str = "banned-players.txt";
const OLD_IP_BANS: &str = "banned-ips.txt";
const OLD_OPS: &str = "ops.txt";
const OLD_WHITELIST: &str = "white-list.txt";
const CONVERTED: &str = ".converted";
const OLD_PLAYERS: &str = "players";
const PLAYER_DATA: &str = "players/data";
const UNKNOWN_PLAYERS: &str = "unknownplayers";
const PLAYER_FILE: &str = ".dat";
const RETRIES: usize = 2;
const RETRY_WAIT: Duration = Duration::from_secs(5);
const SEPARATOR: char = '|';
const COMMENT: char = '#';
const CONVERSION_ERROR: &str = "net.minecraft.server.players.OldUsersConverter$ConversionError";
const NOT_FOUND: &str = "com.mojang.authlib.services.ProfileNotFoundException: Server did not find the requested profile";
const NO_FIRST_PART: &str =
    "java.lang.ArrayIndexOutOfBoundsException: Index 0 out of bounds for length 0";
const CREATED: usize = 1;
const SOURCE: usize = 2;
const EXPIRES: usize = 3;
const REASON: usize = 4;

pub struct OldUsers<'a> {
    pub online: bool,
    pub services: &'a Services,
    pub cache: &'a mut UserCache,
    pub op_level: u8,
    pub world: &'a Path,
}

struct Problem(String);

struct Wording {
    old: &'static str,
    lookup_failed: &'static str,
    unreadable: &'static str,
}

const USER_BANS: Wording = Wording {
    old: OLD_USER_BANS,
    lookup_failed: "Could not lookup user banlist entry for",
    unreadable: "Could not read old user banlist to convert it!",
};
const OP_LIST: Wording = Wording {
    old: OLD_OPS,
    lookup_failed: "Could not lookup oplist entry for",
    unreadable: "Could not read old oplist to convert it!",
};
const WHITE_LIST: Wording = Wording {
    old: OLD_WHITELIST,
    lookup_failed: "Could not lookup user whitelist entry for",
    unreadable: "Could not read old whitelist to convert it!",
};
const IP_BANS_UNREADABLE: &str = "Could not parse old ip banlist to convert it!";
const PLAYER_LOOKUP_FAILED: &str = "Could not lookup user uuid for";

#[derive(Clone, Copy)]
enum Step {
    UserBans,
    IpBans,
    Ops,
    Whitelist,
    Players,
}

const STEPS: [(&str, Step); 5] = [
    ("user banlist", Step::UserBans),
    ("ip banlist", Step::IpBans),
    ("op list", Step::Ops),
    ("whitelist", Step::Whitelist),
    ("player save files", Step::Players),
];

impl OldUsers<'_> {
    pub fn convert(&mut self) -> Result<bool, String> {
        let mut any = false;
        for (what, step) in STEPS {
            let mut converted = self.run(step)?;
            for _ in 0..RETRIES {
                if converted {
                    break;
                }
                log::warn(&format!(
                    "Encountered a problem while converting the {what}, retrying in a few seconds"
                ));
                thread::sleep(RETRY_WAIT);
                converted = self.run(step)?;
            }
            any |= converted;
        }
        Ok(any)
    }

    fn run(&mut self, step: Step) -> Result<bool, String> {
        match step {
            Step::UserBans => self.user_bans(),
            Step::IpBans => self.ip_bans(),
            Step::Ops => self.ops(),
            Step::Whitelist => self.whitelist(),
            Step::Players => self.players(),
        }
    }

    fn user_bans(&mut self) -> Result<bool, String> {
        if !Path::new(OLD_USER_BANS).is_file() {
            return Ok(true);
        }
        let now = JavaDate::now();
        let mut bans = existing(BANNED_PLAYERS, |object| UserBan::parse(object, now))?;
        let users = match read_old_list(OLD_USER_BANS) {
            Ok(users) => users?,
            Err(error) => return Ok(unreadable(USER_BANS.unreadable, &error)),
        };
        let names: Vec<String> = users.iter().map(|(name, _)| name.clone()).collect();
        let looked_up = self.look_up(&names, USER_BANS.lookup_failed, |profile| {
            let Some(parts) = users.get(&profile.name.to_lowercase()) else {
                log::warn(&format!(
                    "Could not convert user banlist entry for {}",
                    profile.name
                ));
                return Err(Problem(format!(
                    "{CONVERSION_ERROR}: Profile not in the conversionlist"
                )));
            };
            let ban = UserBan {
                user: name_and_id_of(&profile),
                details: details(parts),
            };
            bans.add(uuid_to_string(profile.id), ban);
            Ok(())
        });
        finish(&USER_BANS, &bans, looked_up)
    }

    fn ip_bans(&mut self) -> Result<bool, String> {
        if !Path::new(OLD_IP_BANS).is_file() {
            return Ok(true);
        }
        let now = JavaDate::now();
        let mut bans = existing(BANNED_IPS, |object| IpBan::parse(object, now))?;
        let users = match read_old_list(OLD_IP_BANS) {
            Ok(users) => users?,
            Err(error) => return Ok(unreadable(IP_BANS_UNREADABLE, &error)),
        };
        for (ip, parts) in users.iter() {
            bans.add(
                ip.clone(),
                IpBan {
                    details: details(parts),
                },
            );
        }
        if let Err(error) = bans.save() {
            return Ok(unreadable(IP_BANS_UNREADABLE, &error));
        }
        rename_old(OLD_IP_BANS);
        Ok(true)
    }

    fn ops(&mut self) -> Result<bool, String> {
        if !Path::new(OLD_OPS).is_file() {
            return Ok(true);
        }
        let mut ops = existing(OPS, Op::parse)?;
        let names = match read_lines(OLD_OPS) {
            Ok(names) => names,
            Err(error) => return Ok(unreadable(OP_LIST.unreadable, &error)),
        };
        let level = self.op_level;
        let looked_up = self.look_up(&names, OP_LIST.lookup_failed, |profile| {
            ops.add(
                uuid_to_string(profile.id),
                Op::new(name_and_id_of(&profile), level, false),
            );
            Ok(())
        });
        finish(&OP_LIST, &ops, looked_up)
    }

    fn whitelist(&mut self) -> Result<bool, String> {
        if !Path::new(OLD_WHITELIST).is_file() {
            return Ok(true);
        }
        let mut whitelist = existing(WHITELIST, parse_whitelisted)?;
        let names = match read_lines(OLD_WHITELIST) {
            Ok(names) => names,
            Err(error) => return Ok(unreadable(WHITE_LIST.unreadable, &error)),
        };
        let looked_up = self.look_up(&names, WHITE_LIST.lookup_failed, |profile| {
            whitelist.add(uuid_to_string(profile.id), name_and_id_of(&profile));
            Ok(())
        });
        finish(&WHITE_LIST, &whitelist, looked_up)
    }

    fn players(&mut self) -> Result<bool, String> {
        let old = self.world.join(OLD_PLAYERS);
        if !old.is_dir() {
            return Ok(true);
        }
        let names: Vec<String> = fs::read_dir(&old)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|file| file.to_lowercase().ends_with(PLAYER_FILE))
            .map(|file| file[..file.len() - PLAYER_FILE.len()].to_owned())
            .filter(|name| !name.is_empty())
            .collect();
        let (data, unknown) = (
            self.world.join(PLAYER_DATA),
            self.world.join(UNKNOWN_PLAYERS),
        );
        let moved = self.look_up_all(&names, |cache, found| match found {
            Lookup::Found(profile) => {
                cache.remember(&profile);
                let file = file_name_for(&names, &profile.name)?;
                move_player_file(&old, &data, file, &uuid_to_string(profile.id))
            }
            Lookup::Missing(name) => {
                log::warn(&format!("{PLAYER_LOOKUP_FAILED} {name}\n{NOT_FOUND}"));
                let file = file_name_for(&names, &name)?;
                move_player_file(&old, &unknown, file, file)
            }
            Lookup::Failed(name, exception) => {
                Err(backend_failure(PLAYER_LOOKUP_FAILED, &name, &exception))
            }
        });
        Ok(settled(moved))
    }

    fn look_up(
        &mut self,
        names: &[String],
        lookup_failed: &str,
        mut found: impl FnMut(Profile) -> Result<(), Problem>,
    ) -> Result<(), Problem> {
        self.look_up_all(names, |cache, lookup| match lookup {
            Lookup::Found(profile) => {
                cache.remember(&profile);
                found(profile)
            }
            Lookup::Missing(name) => {
                log::warn(&format!("{lookup_failed} {name}\n{NOT_FOUND}"));
                Ok(())
            }
            Lookup::Failed(name, exception) => {
                Err(backend_failure(lookup_failed, &name, &exception))
            }
        })
    }

    fn look_up_all(
        &mut self,
        names: &[String],
        mut each: impl FnMut(&mut UserCache, Lookup) -> Result<(), Problem>,
    ) -> Result<(), Problem> {
        let cache = &mut *self.cache;
        if self.online {
            return self
                .services
                .find_profiles_by_names(names, |lookup| each(cache, lookup));
        }
        for name in names.iter().filter(|name| !name.is_empty()) {
            each(cache, Lookup::Found(Profile::offline(name.clone())))?;
        }
        Ok(())
    }
}

pub fn mob_owner(services: &Services, cache: &mut UserCache, name: &str) -> Option<u128> {
    let mut owner = None;
    let found: Result<(), ()> = services.find_profiles_by_names(&[name.to_owned()], |lookup| {
        match lookup {
            Lookup::Found(profile) => {
                cache.remember(&profile);
                owner.get_or_insert(profile.id);
            }
            Lookup::Missing(name) => {
                log::warn(&format!("{} {name}\n{NOT_FOUND}", WHITE_LIST.lookup_failed))
            }
            Lookup::Failed(name, exception) => {
                log::warn(&format!("{} {name}\n{exception}", WHITE_LIST.lookup_failed))
            }
        }
        Ok(())
    });
    found.ok().and(owner)
}

pub fn old_lists_removed() -> bool {
    let left: Vec<&str> = [OLD_USER_BANS, OLD_IP_BANS, OLD_OPS, OLD_WHITELIST]
        .into_iter()
        .filter(|old| Path::new(old).is_file())
        .collect();
    if left.is_empty() {
        return true;
    }
    log::warn("**** FAILED TO START THE SERVER AFTER ACCOUNT CONVERSION!");
    log::warn("** please remove the following files and restart the server:");
    for old in left {
        log::warn(&format!("* {old}"));
    }
    false
}

fn existing<T>(
    path: &str,
    parse: impl Fn(&serde_json::Map<String, serde_json::Value>) -> Result<Option<(String, T)>, String>,
) -> Result<StoredList<T>, String> {
    let (list, error) = stored::load(Path::new(path), parse);
    match error {
        None => Ok(list),
        Some(LoadError::Io(error)) => {
            log::warn(&format!("Could not load existing file {path}\n{error}"));
            Ok(list)
        }
        Some(LoadError::Invalid(message)) => Err(message),
    }
}

fn finish<T: Entry>(
    wording: &Wording,
    list: &StoredList<T>,
    looked_up: Result<(), Problem>,
) -> Result<bool, String> {
    if !settled(looked_up) {
        return Ok(false);
    }
    if let Err(error) = list.save() {
        return Ok(unreadable(wording.unreadable, &error));
    }
    rename_old(wording.old);
    Ok(true)
}

fn settled(outcome: Result<(), Problem>) -> bool {
    if let Err(Problem(exception)) = &outcome {
        log::error(&format!(
            "Conversion failed, please try again later\n{exception}"
        ));
    }
    outcome.is_ok()
}

fn unreadable(message: &str, error: &io::Error) -> bool {
    log::warn(&format!("{message}\n{error}"));
    false
}

fn backend_failure(lookup_failed: &str, name: &str, exception: &str) -> Problem {
    log::warn(&format!("{lookup_failed} {name}\n{exception}"));
    Problem(format!(
        "{CONVERSION_ERROR}: Could not request user {name} from backend systems\nCaused by: {exception}"
    ))
}

fn rename_old(old: &str) {
    let _ = fs::rename(old, format!("{old}{CONVERTED}"));
}

fn details(parts: &[String]) -> BanDetails {
    let date = |index: usize| {
        parts
            .get(index)
            .and_then(|date| ban_list_dates().parse(date))
    };
    BanDetails::converted(
        date(CREATED),
        parts.get(SOURCE).cloned(),
        date(EXPIRES),
        parts.get(REASON).cloned(),
    )
}

fn read_lines(path: &str) -> io::Result<Vec<String>> {
    let bytes = fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut lines = Vec::new();
    let mut rest = &*text;
    while !rest.is_empty() {
        let end = rest.find(['\n', '\r']).unwrap_or(rest.len());
        lines.push(rest[..end].to_owned());
        rest = &rest[end..];
        rest = rest
            .strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix(['\n', '\r']))
            .unwrap_or(rest);
    }
    Ok(lines)
}

fn read_old_list(path: &str) -> io::Result<Result<JavaHashMap<String, Vec<String>>, String>> {
    let mut users = JavaHashMap::default();
    for line in read_lines(path)? {
        let line = line.trim_matches(|symbol: char| symbol <= ' ');
        if line.starts_with(COMMENT) || line.is_empty() {
            continue;
        }
        let mut parts: Vec<String> = line.split(SEPARATOR).map(str::to_owned).collect();
        while parts.last().is_some_and(String::is_empty) {
            parts.pop();
        }
        let Some(first) = parts.first() else {
            return Ok(Err(NO_FIRST_PART.to_owned()));
        };
        users.insert(first.to_lowercase(), parts);
    }
    Ok(Ok(users))
}

fn file_name_for<'a>(names: &'a [String], profile_name: &str) -> Result<&'a str, Problem> {
    let wanted = profile_name.to_lowercase();
    names
        .iter()
        .find(|name| name.to_lowercase() == wanted)
        .map(String::as_str)
        .ok_or_else(|| {
            Problem(format!(
                "{CONVERSION_ERROR}: Could not find the filename for {profile_name} anymore"
            ))
        })
}

fn move_player_file(from: &Path, to: &Path, old_name: &str, new_name: &str) -> Result<(), Problem> {
    let created = if to.exists() {
        to.is_dir()
    } else {
        fs::create_dir_all(to).is_ok()
    };
    if !created {
        let folder = to
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        return Err(Problem(format!(
            "{CONVERSION_ERROR}: Can't create directory {folder} in world save directory."
        )));
    }
    let source = from.join(format!("{old_name}{PLAYER_FILE}"));
    fs::rename(source, to.join(format!("{new_name}{PLAYER_FILE}"))).map_err(|_| {
        Problem(format!(
            "{CONVERSION_ERROR}: Could not convert file for {old_name}"
        ))
    })
}
