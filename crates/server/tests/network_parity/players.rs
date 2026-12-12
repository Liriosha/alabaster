use std::fs;
use std::path::Path;

use calcite_java::uuid::{name_uuid_from_bytes, uuid_to_string};

pub const OPERATOR: &str = "Operator";
pub const BANNED: &str = "Banned";
pub const BANNED_FOREVER: &str = "Forever";
pub const BAN_EXPIRED: &str = "Expired";
pub const BAN_ROLLED_OVER: &str = "Rollover";
pub const BAN_IN_GMT: &str = "Zoned";
const CACHED: &str = super::commands::ASKER;
const FILES: [&str; 5] = [
    "usercache.json",
    "banned-players.json",
    "banned-ips.json",
    "ops.json",
    "whitelist.json",
];

pub fn offline_uuid(name: &str) -> String {
    uuid_to_string(name_uuid_from_bytes(
        format!("OfflinePlayer:{name}").as_bytes(),
    ))
}

pub fn uuid_array(name: &str) -> String {
    let uuid = name_uuid_from_bytes(format!("OfflinePlayer:{name}").as_bytes());
    let parts: Vec<String> = (0..4)
        .map(|part| ((uuid >> (96 - 32 * part)) as u32 as i32).to_string())
        .collect();
    format!("[I;{}]", parts.join(","))
}

pub fn write_inputs(dir: &Path, whitelisted: &[&str]) {
    let whitelist: Vec<String> = whitelisted
        .iter()
        .map(|name| format!(r#"{{"uuid": "{}", "name": "{name}"}}"#, offline_uuid(name)))
        .collect();
    let cached = CACHED;
    let files = [
        ("whitelist.json", format!("[{}]", whitelist.join(", "))),
        (
            "ops.json",
            format!(
                r#"[
                    {{"uuid": "{}", "name": "{OPERATOR}", "level": 3, "bypassesPlayerLimit": false}},
                    {{"uuid": "1-2-3-4-5", "name": "Short uuid", "level": 9}},
                    {{"uuid": "not a uuid", "name": "Dropped"}},
                    {{"uuid": "00000000-0000-0000-0000-00000000000A", "name": "Text <level>", "level": "2", "bypassesPlayerLimit": "TRUE"}},
                    {{"name": "No uuid"}}
                ]"#,
                offline_uuid(OPERATOR)
            ),
        ),
        (
            "banned-players.json",
            format!(
                r#"[
                    {{"uuid": "{}", "name": "{BANNED}", "created": "2024-01-02 03:04:05 +0000", "source": "Console", "expires": "2099-07-01 12:00:00 +0000", "reason": "Griefing <&> 'quoted' \u2028 caf\u00e9"}},
                    {{"uuid": "{}", "name": "{BANNED_FOREVER}", "created": "2024-01-02 03:04:05 +0000", "expires": "forever"}},
                    {{"uuid": "{}", "name": "Winter", "created": "2023-12-24 18:00:00 -0500", "expires": "2099-12-31 23:59:59 +0100", "reason": 42}},
                    {{"uuid": "{}", "name": "{BAN_EXPIRED}", "created": "2019-01-01 00:00:00 +0000", "expires": "2020-01-01 00:00:00 +0000", "reason": "Old"}},
                    {{"uuid": "{}", "name": "{BAN_ROLLED_OVER}", "created": "2024-1-2 3:4:5 +0000", "expires": "2099-13-32 24:60:61 -0130", "reason": "Lenient"}},
                    {{"uuid": "{}", "name": "{BAN_IN_GMT}", "created": "2024-01-02 03:04:05 GMT", "expires": "  2098-06-01 12:00:00.9 gmt+2:30 trailing", "reason": "Zones"}}
                ]"#,
                offline_uuid(BANNED),
                offline_uuid(BANNED_FOREVER),
                offline_uuid("Winter"),
                offline_uuid(BAN_EXPIRED),
                offline_uuid(BAN_ROLLED_OVER),
                offline_uuid(BAN_IN_GMT)
            ),
        ),
        (
            "banned-ips.json",
            r#"[
                {"ip": "10.1.2.3", "created": "2024-01-02 03:04:05 +0000", "source": "Server", "expires": "forever", "reason": "Spam"},
                {"ip": "192.168.0.1", "created": "2024-05-05 05:05:05 -0300"},
                {"source": "No ip"}
            ]"#
            .to_owned(),
        ),
        (
            "usercache.json",
            format!(
                r#"[
                    {{"name": "{cached}", "uuid": "{}", "expiresOn": "2099-01-01 00:00:00 +0000"}},
                    5,
                    {{"name": "Duplicate", "uuid": "{}", "expiresOn": "2098-01-01 00:00:00 +0000"}},
                    {{"name": "Bad date", "uuid": "{}", "expiresOn": "soon"}},
                    {{"name": "Second", "uuid": "{}", "expiresOn": "2097-06-15 10:30:00 -0700"}}
                ]"#,
                offline_uuid(cached),
                offline_uuid(cached),
                offline_uuid("Bad date"),
                offline_uuid("Second")
            ),
        ),
    ];
    for (name, text) in files {
        fs::write(dir.join(name), text).expect("scratch dir is writable");
    }
}

pub fn compare_files(vanilla: &Path, ours: &Path) -> Vec<String> {
    compare_masked(vanilla, ours, |text| text)
}

pub fn compare_final_files(vanilla: &Path, ours: &Path) -> Vec<String> {
    compare_masked(vanilla, ours, mask_dates)
}

fn compare_masked(vanilla: &Path, ours: &Path, mask: fn(String) -> String) -> Vec<String> {
    FILES
        .iter()
        .filter_map(|name| {
            let read = |dir: &Path| mask(fs::read_to_string(dir.join(name)).unwrap_or_default());
            let (vanilla_text, our_text) = (read(vanilla), read(ours));
            (vanilla_text != our_text)
                .then(|| format!("{name}:\n  vanilla {vanilla_text:?}\n  ours    {our_text:?}"))
        })
        .collect()
}

fn mask_dates(text: String) -> String {
    const SHAPE: &[u8] = b"0000-00-00 00:00:00 +0000";
    let bytes = text.as_bytes();
    let matches_at = |start: usize| {
        bytes.len() >= start + SHAPE.len()
            && SHAPE.iter().enumerate().all(|(offset, &expected)| {
                let actual = bytes[start + offset];
                match expected {
                    b'0' => actual.is_ascii_digit(),
                    b'+' => actual == b'+' || actual == b'-',
                    other => actual == other,
                }
            })
    };
    let mut masked = String::with_capacity(text.len());
    let mut index = 0;
    while index < bytes.len() {
        if matches_at(index) {
            masked.push_str("<date>");
            index += SHAPE.len();
            continue;
        }
        let character = text[index..]
            .chars()
            .next()
            .expect("index is on a character boundary");
        masked.push(character);
        index += character.len_utf8();
    }
    masked
}
