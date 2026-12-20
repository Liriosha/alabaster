use std::collections::HashSet;
use std::io;
use std::path::Path;

use calcite_codec::{
    DataResult, Fields, boolean, enum_name, field, int, list, map, optional_field, uuid,
};
use calcite_nbt::{Compound, Tag};
use calcite_world::{Parsed, decode_entries, identifier_key, map_entry, write_saved_data};

use super::super::component::{Component, Decoding, decode, encode};
use super::{BarId, BossBar, BossBars, COLORS, DEFAULT_MAX, OVERLAYS, PlayerUuid, WHITE};
use crate::world::boss_event;

pub const BOSS_BARS_FILE: &str = "custom_boss_events";
const NAME: &str = "Name";
const VISIBLE: &str = "Visible";
const VALUE: &str = "Value";
const MAX: &str = "Max";
const COLOR: &str = "Color";
const OVERLAY: &str = "Overlay";
const DARKEN_SCREEN: &str = "DarkenScreen";
const PLAY_BOSS_MUSIC: &str = "PlayBossMusic";
const CREATE_WORLD_FOG: &str = "CreateWorldFog";
const PLAYERS: &str = "Players";
const FLAGS: [(&str, u8); 3] = [
    (DARKEN_SCREEN, boss_event::DARKEN_SCREEN),
    (PLAY_BOSS_MUSIC, boss_event::PLAY_BOSS_MUSIC),
    (CREATE_WORLD_FOG, boss_event::CREATE_WORLD_FOG),
];

struct Packed {
    name: Component,
    visible: bool,
    value: i32,
    max: i32,
    color: usize,
    overlay: usize,
    properties: u8,
    players: Vec<u128>,
}

impl BossBars {
    pub fn load(saved: Option<&Compound>) -> Parsed<BossBars> {
        let mut bars = BossBars {
            dirty: saved.is_none(),
            ..BossBars::default()
        };
        let empty = Compound::new();
        let mut seen = HashSet::new();
        let (entries, problem) =
            decode_entries(saved.unwrap_or(&empty), |key, tag| {
                match map_entry(identifier_key(key), unpack(tag)) {
                    (Some((id, _)), _) if !seen.insert(id.clone()) => {
                        (None, Some(format!("Duplicate entry for key: '{id}'")))
                    }
                    decoded => decoded,
                }
            });
        for (id, packed) in entries {
            let bar = restore(&id, packed);
            bars.bars.insert(BarId(id), bar);
        }
        Parsed {
            value: bars,
            problem,
        }
    }

    pub fn save_if_dirty(&mut self, folder: &Path) -> io::Result<()> {
        if !self.take_dirty() {
            return Ok(());
        }
        let mut data = Compound::new();
        for (id, bar) in self.bars.iter() {
            data.insert(id.0.clone(), Tag::Compound(pack(bar)));
        }
        write_saved_data(folder, BOSS_BARS_FILE, data)
    }
}

fn unpack(tag: &Tag) -> DataResult<'_, Packed> {
    map(tag).flat_map(|packed| {
        let mut fields = Fields::new();
        let name = fields.take(field(packed, NAME, |name| decode(&Decoding::new(), name)));
        let visible = fields.take(optional_field(packed, VISIBLE, boolean));
        let value = fields.take(optional_field(packed, VALUE, int));
        let max = fields.take(optional_field(packed, MAX, int));
        let color = fields.take(optional_field(packed, COLOR, |color| {
            enum_name(color, &COLORS.map(|(name, _)| name))
        }));
        let overlay = fields.take(optional_field(packed, OVERLAY, |overlay| {
            enum_name(overlay, &OVERLAYS)
        }));
        let flags = FLAGS.map(|(key, flag)| {
            fields
                .take(optional_field(packed, key, boolean))
                .map(|set| (set, flag))
        });
        let players = fields.take(optional_field(packed, PLAYERS, |players| {
            list(players, uuid)
        }));
        fields.finish(|| {
            let properties = flags.into_iter().try_fold(0, |set, flag| {
                let (on, flag) = flag?;
                Some(if on.unwrap_or(false) { set | flag } else { set })
            })?;
            Some(Packed {
                name: name?,
                visible: visible?.unwrap_or(false),
                value: value?.unwrap_or(0),
                max: max?.unwrap_or(DEFAULT_MAX),
                color: color?.unwrap_or(WHITE),
                overlay: overlay?.unwrap_or(0),
                properties,
                players: players?.unwrap_or_default(),
            })
        })
    })
}

fn restore(id: &str, packed: Packed) -> BossBar {
    let uuid =
        calcite_java::uuid::random_uuid().expect("the operating system provides random numbers");
    let mut bar = BossBar::new(id, packed.name, uuid);
    let mut ignored = Vec::new();
    bar.set_visible(packed.visible, &mut ignored);
    bar.set_value(packed.value, &mut ignored);
    bar.set_max(packed.max, &mut ignored);
    bar.set_color(packed.color, &mut ignored);
    bar.set_overlay(packed.overlay, &mut ignored);
    bar.event.set_properties(packed.properties, &mut ignored);
    for player in packed.players {
        bar.players.insert(PlayerUuid(player));
    }
    bar
}

fn pack(bar: &BossBar) -> Compound {
    let mut packed = Compound::new();
    packed.insert(NAME.to_owned(), encode(&bar.name));
    if bar.visible() {
        packed.insert(VISIBLE.to_owned(), Tag::Byte(1));
    }
    let properties = bar.event.event().properties();
    if bar.value != 0 {
        packed.insert(VALUE.to_owned(), Tag::Int(bar.value));
    }
    if bar.max != DEFAULT_MAX {
        packed.insert(MAX.to_owned(), Tag::Int(bar.max));
    }
    if bar.color != WHITE {
        packed.insert(
            COLOR.to_owned(),
            Tag::String(COLORS[bar.color].0.to_owned()),
        );
    }
    if bar.overlay != 0 {
        packed.insert(
            OVERLAY.to_owned(),
            Tag::String(OVERLAYS[bar.overlay].to_owned()),
        );
    }
    for (key, flag) in FLAGS {
        if properties & flag != 0 {
            packed.insert(key.to_owned(), Tag::Byte(1));
        }
    }
    if !bar.players.is_empty() {
        let players = bar
            .players
            .iter()
            .map(|player| Tag::from_uuid(player.0))
            .collect();
        packed.insert(PLAYERS.to_owned(), Tag::List(players));
    }
    packed
}
