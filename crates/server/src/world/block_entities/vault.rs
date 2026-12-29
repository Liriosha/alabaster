use calcite_codec::{self as codec, DataResult, Number};
use calcite_data::identifier;
use calcite_items::ItemStack;
use calcite_nbt::{Compound, Tag};

use crate::game::entities::load_codecs::uuid;

const CONFIG: &str = "config";
const SHARED_DATA: &str = "shared_data";
const SERVER_DATA: &str = "server_data";
const LOOT_TABLE: &str = "loot_table";
const ACTIVATION_RANGE: &str = "activation_range";
const DEACTIVATION_RANGE: &str = "deactivation_range";
const KEY_ITEM: &str = "key_item";
const DISPLAY_TABLE: &str = "override_loot_table_to_display";
const DISPLAY_ITEM: &str = "display_item";
const CONNECTED_PLAYERS: &str = "connected_players";
const PARTICLES_RANGE: &str = "connected_particles_range";
const REWARDED_PLAYERS: &str = "rewarded_players";
const RESUMES_AT: &str = "state_updating_resumes_at";
const ITEMS_TO_EJECT: &str = "items_to_eject";
const TOTAL_EJECTIONS: &str = "total_ejections_needed";
const DEFAULT_TABLE: &str = "minecraft:chests/trial_chambers/reward";
const DEFAULT_KEY: &str = "minecraft:trial_key";
const DEFAULT_ACTIVATION: f64 = 4.0;
const DEFAULT_DEACTIVATION: f64 = 4.5;

#[derive(Clone, Debug, PartialEq)]
pub struct VaultConfig {
    pub loot_table: String,
    pub activation_range: f64,
    pub deactivation_range: f64,
    pub key_item: ItemStack,
    pub display_table: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VaultShared {
    pub display_item: Option<ItemStack>,
    pub connected_players: Vec<u128>,
    pub particles_range: f64,
    pub dirty: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VaultServer {
    pub rewarded_players: Vec<u128>,
    pub resumes_at: i64,
    pub items_to_eject: Vec<ItemStack>,
    pub total_ejections: i32,
    pub last_insert_fail: i64,
    pub dirty: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Vault {
    pub config: VaultConfig,
    pub shared: VaultShared,
    pub server: VaultServer,
}

fn default_key() -> ItemStack {
    ItemStack::decode(&key_tag()).unwrap_or_else(|| unreachable!("the trial key is a vanilla item"))
}

fn key_tag() -> Tag {
    let mut key = Compound::new();
    key.insert("id".to_owned(), Tag::String(DEFAULT_KEY.to_owned()));
    key.insert("count".to_owned(), Tag::Int(1));
    Tag::Compound(key)
}

impl Default for VaultConfig {
    fn default() -> VaultConfig {
        VaultConfig {
            loot_table: DEFAULT_TABLE.to_owned(),
            activation_range: DEFAULT_ACTIVATION,
            deactivation_range: DEFAULT_DEACTIVATION,
            key_item: default_key(),
            display_table: None,
        }
    }
}

impl Default for Vault {
    fn default() -> Vault {
        let shared = VaultShared {
            particles_range: DEFAULT_DEACTIVATION,
            ..VaultShared::default()
        };
        Vault {
            config: VaultConfig::default(),
            shared,
            server: VaultServer::default(),
        }
    }
}

fn double(tag: &Compound, key: &str, default: f64) -> f64 {
    tag.get(key)
        .and_then(|value| codec::number(value).into_result().ok())
        .map_or(default, Number::double_value)
}

pub(super) fn long(tag: &Compound, key: &str) -> i64 {
    tag.get(key)
        .and_then(|value| codec::long(value).into_result().ok())
        .unwrap_or(0)
}

fn table(tag: &Compound, key: &str) -> Option<String> {
    tag.string(key).and_then(identifier::parse)
}

pub(super) fn uuids(tag: &Compound, key: &str) -> Vec<u128> {
    let Some(DataResult::Success(listed)) = tag.get(key).map(|listed| codec::list(listed, uuid))
    else {
        return Vec::new();
    };
    let mut found: Vec<u128> = Vec::new();
    for uuid in listed {
        if !found.contains(&uuid) {
            found.push(uuid);
        }
    }
    found
}

fn stacks(tag: &Compound, key: &str) -> Vec<ItemStack> {
    match tag.get(key) {
        Some(Tag::List(items)) => items
            .iter()
            .map(|item| ItemStack::decode(item).filter(|stack| !stack.is_empty()))
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

impl VaultConfig {
    fn load(tag: &Compound) -> Option<VaultConfig> {
        let defaults = VaultConfig::default();
        let config = VaultConfig {
            loot_table: table(tag, LOOT_TABLE).unwrap_or(defaults.loot_table),
            activation_range: double(tag, ACTIVATION_RANGE, defaults.activation_range),
            deactivation_range: double(tag, DEACTIVATION_RANGE, defaults.deactivation_range),
            key_item: tag
                .get(KEY_ITEM)
                .and_then(ItemStack::decode)
                .unwrap_or_else(|| ItemStack::new(0, 0, Default::default())),
            display_table: table(tag, DISPLAY_TABLE),
        };
        (config.activation_range <= config.deactivation_range).then_some(config)
    }

    fn save(&self) -> Tag {
        let mut tag = Compound::new();
        if self.loot_table != DEFAULT_TABLE {
            tag.insert(LOOT_TABLE.to_owned(), Tag::String(self.loot_table.clone()));
        }
        if self.activation_range != DEFAULT_ACTIVATION {
            tag.insert(
                ACTIVATION_RANGE.to_owned(),
                Tag::Double(self.activation_range),
            );
        }
        if self.deactivation_range != DEFAULT_DEACTIVATION {
            tag.insert(
                DEACTIVATION_RANGE.to_owned(),
                Tag::Double(self.deactivation_range),
            );
        }
        if !self.key_item.is_empty() {
            tag.insert(KEY_ITEM.to_owned(), self.key_item.encode());
        }
        if let Some(display) = &self.display_table {
            tag.insert(DISPLAY_TABLE.to_owned(), Tag::String(display.clone()));
        }
        Tag::Compound(tag)
    }
}

impl VaultShared {
    fn load(tag: &Compound) -> VaultShared {
        VaultShared {
            display_item: tag
                .get(DISPLAY_ITEM)
                .and_then(ItemStack::decode)
                .filter(|stack| !stack.is_empty()),
            connected_players: uuids(tag, CONNECTED_PLAYERS),
            particles_range: double(tag, PARTICLES_RANGE, DEFAULT_DEACTIVATION),
            dirty: false,
        }
    }

    pub fn save(&self) -> Tag {
        let mut tag = Compound::new();
        if let Some(display) = &self.display_item {
            tag.insert(DISPLAY_ITEM.to_owned(), display.encode());
        }
        if !self.connected_players.is_empty() {
            tag.insert(
                CONNECTED_PLAYERS.to_owned(),
                Tag::List(
                    self.connected_players
                        .iter()
                        .copied()
                        .map(Tag::from_uuid)
                        .collect(),
                ),
            );
        }
        if self.particles_range != DEFAULT_DEACTIVATION {
            tag.insert(
                PARTICLES_RANGE.to_owned(),
                Tag::Double(self.particles_range),
            );
        }
        Tag::Compound(tag)
    }
}

impl VaultServer {
    fn load(&mut self, tag: &Compound) {
        self.rewarded_players = uuids(tag, REWARDED_PLAYERS);
        self.resumes_at = long(tag, RESUMES_AT);
        self.items_to_eject = stacks(tag, ITEMS_TO_EJECT);
    }

    fn save(&self) -> Tag {
        let mut tag = Compound::new();
        if !self.rewarded_players.is_empty() {
            tag.insert(
                REWARDED_PLAYERS.to_owned(),
                Tag::List(
                    self.rewarded_players
                        .iter()
                        .copied()
                        .map(Tag::from_uuid)
                        .collect(),
                ),
            );
        }
        if self.resumes_at != 0 {
            tag.insert(RESUMES_AT.to_owned(), Tag::Long(self.resumes_at));
        }
        if !self.items_to_eject.is_empty() {
            tag.insert(
                ITEMS_TO_EJECT.to_owned(),
                Tag::List(self.items_to_eject.iter().map(ItemStack::encode).collect()),
            );
        }
        if self.total_ejections != 0 {
            tag.insert(TOTAL_EJECTIONS.to_owned(), Tag::Int(self.total_ejections));
        }
        Tag::Compound(tag)
    }
}

impl Vault {
    pub fn load(&mut self, tag: &Compound) {
        if let Some(server) = tag.compound(SERVER_DATA) {
            self.server.load(server);
        }
        self.config = tag
            .compound(CONFIG)
            .and_then(VaultConfig::load)
            .unwrap_or_default();
        if let Some(shared) = tag.compound(SHARED_DATA) {
            self.shared = VaultShared {
                dirty: self.shared.dirty,
                ..VaultShared::load(shared)
            };
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        tag.insert(CONFIG.to_owned(), self.config.save());
        tag.insert(SHARED_DATA.to_owned(), self.shared.save());
        tag.insert(SERVER_DATA.to_owned(), self.server.save());
    }

    pub fn update_tag(&self) -> Compound {
        let mut tag = Compound::new();
        tag.insert(SHARED_DATA.to_owned(), self.shared.save());
        tag
    }
}
