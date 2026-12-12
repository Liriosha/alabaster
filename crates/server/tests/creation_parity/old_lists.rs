use std::fs;
use std::io::Write;
use std::path::Path;

use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::Value;

const LISTS: [&str; 4] = [
    "banned-players.json",
    "banned-ips.json",
    "ops.json",
    "whitelist.json",
];
const OLD_LISTS: [&str; 4] = [
    "banned-players.txt",
    "banned-ips.txt",
    "ops.txt",
    "white-list.txt",
];
const USER_CACHE: &str = "usercache.json";
const EXPIRY: &str = "expiresOn";
const OLD_PLAYER: &str = "world/players/Erin.dat";
const EMPTY_COMPOUND: [u8; 4] = [10, 0, 0, 0];
const MOVED_FOLDERS: [&str; 2] = ["world/players/data", "world/unknownplayers"];
const OLD_BANS: &str = "# Updated 1/1/14 12:00 AM by Minecraft 1.7.2
# victim name | ban date | banned by | banned until | reason

Griefer|2014-01-01 10:00:00 +0000|Admin|Forever|Being rude
  OtherOne|2014-02-02 11:11:11 +0100|(Unknown)|2030-01-01 00:00:00 +0000|x|extra
Third|2014-03-03 12:00:00 +0000||
griefer|2015-01-01 10:00:00 +0000|Second|Forever|Twice
|2015-01-01 10:00:00 +0000|Nobody
";
const OLD_IP_BANS: &str = "1.2.3.4|2014-01-01 10:00:00 +0000|Admin|Forever|Spam\r\n5.6.7.8|2014-01-01 10:00:00 +0000\rFE80::1|2014-01-01 10:00:00 +0000|Admin|2031-01-01 00:00:00 +0000";
const OLD_OPS: &str = "Alice\nbob\n\n# not a comment\nAlice\n";
const OLD_WHITELIST: &str = "Carol\n dave \nErin";
const ONLINE_OPS: &str =
    "Alice\nBOB\ncarol\nDave\nErin\nFrank\nGrace\nHeidi\nIvan\nJudy\nGhostly\nMallory\n";
const ONLINE_BANS: &str = "Ghostban|2014-01-01 10:00:00 +0000|Admin|Forever|Gone\ntrent|2014-01-01 10:00:00 +0000|Admin|Forever|Found\n";
const ONLINE_WHITELIST: &str = "Victor\nGhostlist\n";
const ONLINE_PLAYERS: [&str; 2] = ["world/players/walter.dat", "world/players/Ghostfile.dat"];
const EXISTING_OPS: &str = r#"[{"uuid":"11111111-2222-4333-8444-555555555555","name":"Kept","level":2,"bypassesPlayerLimit":true}]"#;

pub fn with_old_lists(dir: &Path) {
    write(dir, OLD_LISTS[0], OLD_BANS);
    write(dir, OLD_LISTS[1], OLD_IP_BANS);
    write(dir, OLD_LISTS[2], OLD_OPS);
    write(dir, OLD_LISTS[3], OLD_WHITELIST);
    write(dir, LISTS[2], EXISTING_OPS);
    fs::create_dir_all(dir.join("world/players")).expect("the scratch dir is writable");
    fs::write(dir.join(OLD_PLAYER), old_player()).expect("the scratch dir is writable");
}

pub fn with_online_lists(dir: &Path) {
    write(dir, OLD_LISTS[0], ONLINE_BANS);
    write(dir, OLD_LISTS[2], ONLINE_OPS);
    write(dir, OLD_LISTS[3], ONLINE_WHITELIST);
    fs::create_dir_all(dir.join("world/players")).expect("the scratch dir is writable");
    for player in ONLINE_PLAYERS {
        fs::write(dir.join(player), old_player()).expect("the scratch dir is writable");
    }
}

pub fn with_outage_list(dir: &Path) {
    write(dir, OLD_LISTS[3], "Outage\n");
}

pub fn with_only_pipes(dir: &Path) {
    write(dir, OLD_LISTS[0], "Griefer\n||\n");
}

pub fn with_stuck_old_list(dir: &Path) {
    write(dir, OLD_LISTS[2], "Alice\n");
    fs::create_dir_all(dir.join("ops.txt.converted/kept")).expect("the scratch dir is writable");
}

pub fn with_broken_new_list(dir: &Path) {
    write(dir, OLD_LISTS[3], "Carol\n");
    write(dir, LISTS[3], r#"[{"uuid":"#);
}

pub fn compare(vanilla: &Path, ours: &Path) -> Vec<String> {
    let mut failures = Vec::new();
    for list in LISTS {
        let (left, right) = (read(vanilla, list), read(ours, list));
        if left != right {
            failures.push(format!(
                "{list} differs\n  vanilla {left}\n  ours    {right}"
            ));
        }
    }
    let (left, right) = (cached(vanilla), cached(ours));
    if left != right {
        failures.push(format!(
            "{USER_CACHE} differs\n  vanilla {left:?}\n  ours    {right:?}"
        ));
    }
    let (left, right) = (files(vanilla), files(ours));
    if left != right {
        failures.push(format!(
            "the converted files differ\n  vanilla {left:?}\n  ours    {right:?}"
        ));
    }
    failures
}

fn old_player() -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(&EMPTY_COMPOUND)
        .expect("memory is writable");
    encoder.finish().expect("memory is writable")
}

fn write(dir: &Path, name: &str, text: &str) {
    fs::write(dir.join(name), text).expect("the scratch dir is writable");
}

fn read(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(name)).unwrap_or_else(|error| format!("unreadable: {error}"))
}

fn cached(dir: &Path) -> Vec<Value> {
    let Ok(Value::Array(mut entries)) = serde_json::from_str(&read(dir, USER_CACHE)) else {
        return vec![Value::String(read(dir, USER_CACHE))];
    };
    for entry in &mut entries {
        if let Some(object) = entry.as_object_mut() {
            object.remove(EXPIRY);
        }
    }
    entries
}

fn files(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".txt"))
        .collect();
    for folder in MOVED_FOLDERS {
        for entry in fs::read_dir(dir.join(folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            let kept = fs::read(entry.path()).is_ok_and(|bytes| bytes == old_player());
            found.push(format!(
                "{folder}/{} {kept}",
                entry.file_name().to_string_lossy()
            ));
        }
    }
    for entry in fs::read_dir(dir.join("world/players"))
        .into_iter()
        .flatten()
        .flatten()
    {
        found.push(format!(
            "world/players/{}",
            entry.file_name().to_string_lossy()
        ));
    }
    found.sort();
    found
}
