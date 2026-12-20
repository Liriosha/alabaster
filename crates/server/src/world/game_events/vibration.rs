use calcite_codec::{self as codec, DataResult, Fields};
use calcite_data::{GameEvent, identifier};
use calcite_nbt::{Compound, Tag};

use super::{Source, containing};
use crate::game::entities::load_codecs::{uuid, vector};

const EVENT: &str = "event";
const SELECTOR: &str = "selector";
const TICK: &str = "tick";
const EVENT_DELAY: &str = "event_delay";
const GAME_EVENT: &str = "game_event";
const DISTANCE: &str = "distance";
const POS: &str = "pos";
const SOURCE: &str = "source";
const PROJECTILE_OWNER: &str = "projectile_owner";
const NO_TICK: i64 = -1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VibrationInfo {
    pub event: GameEvent,
    pub distance: f32,
    pub pos: [f64; 3],
    pub source: Option<Source>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vibrations {
    pub current: Option<VibrationInfo>,
    pub travel_ticks: i32,
    pub candidate: Option<(VibrationInfo, i64)>,
    pub reload_particle: bool,
}

impl Vibrations {
    pub fn add_candidate(&mut self, vibration: VibrationInfo, tick: i64) {
        if self.replaces(&vibration, tick) {
            self.candidate = Some((vibration, tick));
        }
    }

    fn replaces(&self, vibration: &VibrationInfo, tick: i64) -> bool {
        let Some((previous, previous_tick)) = &self.candidate else {
            return true;
        };
        if tick != *previous_tick {
            return false;
        }
        if vibration.distance < previous.distance {
            return true;
        }
        vibration.distance <= previous.distance
            && vibration.event.vibration_frequency() > previous.event.vibration_frequency()
    }

    pub fn chosen(&self, time: i64) -> Option<VibrationInfo> {
        self.candidate
            .filter(|&(_, tick)| tick < time)
            .map(|(vibration, _)| vibration)
    }

    pub fn stale_sources(&self) -> Vec<u128> {
        self.infos()
            .filter_map(|vibration| vibration.source)
            .filter(|source| source.stale)
            .map(|source| source.uuid)
            .collect()
    }

    pub fn refresh_sources(&mut self, fresh: &[Source]) {
        let refreshed = |vibration: &mut VibrationInfo| {
            if let Some(source) = &mut vibration.source
                && let Some(found) = fresh
                    .iter()
                    .find(|found| source.stale && found.uuid == source.uuid)
            {
                *source = *found;
            }
        };
        self.current.iter_mut().for_each(refreshed);
        self.candidate
            .iter_mut()
            .for_each(|(vibration, _)| refreshed(vibration));
    }

    fn infos(&self) -> impl Iterator<Item = &VibrationInfo> {
        self.current
            .iter()
            .chain(self.candidate.iter().map(|(vibration, _)| vibration))
    }

    pub fn load(tag: Option<&Tag>) -> Vibrations {
        Vibrations::decode(tag).unwrap_or_default()
    }

    fn decode(tag: Option<&Tag>) -> Option<Vibrations> {
        let data = codec::map(tag?).flat_map(|data| {
            let mut fields = Fields::new();
            let current = fields.take(codec::lenient_optional_field(data, EVENT, load_info));
            let candidate = fields.take(codec::field(data, SELECTOR, load_selector));
            let travel_ticks = fields.take(codec::optional_field(data, EVENT_DELAY, non_negative));
            fields.finish(|| {
                Some(Vibrations {
                    current: current?,
                    travel_ticks: travel_ticks?.unwrap_or(0),
                    candidate: candidate?,
                    reload_particle: true,
                })
            })
        });
        data.result_or_partial()
    }

    pub fn save(&self) -> Tag {
        let mut tag = Compound::new();
        if let Some(current) = &self.current {
            tag.insert(EVENT.to_owned(), save_info(current));
        }
        let mut selector = Compound::new();
        if let Some((vibration, _)) = &self.candidate {
            selector.insert(EVENT.to_owned(), save_info(vibration));
        }
        selector.insert(
            TICK.to_owned(),
            Tag::Long(self.candidate.map_or(NO_TICK, |(_, tick)| tick)),
        );
        tag.insert(SELECTOR.to_owned(), Tag::Compound(selector));
        tag.insert(EVENT_DELAY.to_owned(), Tag::Int(self.travel_ticks));
        Tag::Compound(tag)
    }
}

impl VibrationInfo {
    pub fn origin(&self) -> [i32; 3] {
        containing(self.pos)
    }
}

fn load_selector(tag: &Tag) -> DataResult<'_, Option<(VibrationInfo, i64)>> {
    codec::map(tag).flat_map(|selector| {
        let mut fields = Fields::new();
        let event = fields.take(codec::lenient_optional_field(selector, EVENT, load_info));
        let tick = fields.take(codec::field(selector, TICK, codec::long));
        fields.finish(|| {
            let tick = tick?;
            Some(event?.map(|event| (event, tick)))
        })
    })
}

fn non_negative(tag: &Tag) -> DataResult<'_, i32> {
    codec::int(tag).flat_map(|value| {
        if value >= 0 {
            DataResult::Success(value)
        } else {
            DataResult::error(move || format!("Value must be non-negative: {value}"))
        }
    })
}

fn game_event(tag: &Tag) -> DataResult<'_, GameEvent> {
    codec::string(tag).flat_map(|name| match identifier::parse(&name).and_then(|name| GameEvent::from_name(&name)) {
        Some(event) => DataResult::Success(event),
        None => DataResult::error(move || format!("Unknown registry key in ResourceKey[minecraft:root / minecraft:game_event]: {name}")),
    })
}

fn distance(tag: &Tag) -> DataResult<'_, f32> {
    codec::float(tag).flat_map(|value| {
        if (0.0..=f32::MAX).contains(&value) {
            DataResult::Success(value)
        } else {
            DataResult::error(move || format!("Value {value} outside of range [0:{}]", f32::MAX))
        }
    })
}

fn load_info(tag: &Tag) -> DataResult<'_, VibrationInfo> {
    codec::map(tag).flat_map(|info| {
        let mut fields = Fields::new();
        let event = fields.take(codec::field(info, GAME_EVENT, game_event));
        let distance = fields.take(codec::field(info, DISTANCE, distance));
        let pos = fields.take(codec::field(info, POS, vector));
        let source = fields.take(codec::lenient_optional_field(info, SOURCE, uuid));
        let projectile_owner =
            fields.take(codec::lenient_optional_field(info, PROJECTILE_OWNER, uuid));
        fields.finish(|| {
            let projectile_owner = projectile_owner?;
            Some(VibrationInfo {
                event: event?,
                distance: distance?,
                pos: pos?,
                source: source?.map(|uuid| Source {
                    uuid,
                    projectile_owner,
                    stale: true,
                    ..Source::default()
                }),
            })
        })
    })
}

fn save_info(vibration: &VibrationInfo) -> Tag {
    let mut tag = Compound::new();
    tag.insert(
        GAME_EVENT.to_owned(),
        Tag::String(vibration.event.name().to_owned()),
    );
    tag.insert(DISTANCE.to_owned(), Tag::Float(vibration.distance));
    tag.insert(
        POS.to_owned(),
        Tag::List(
            vibration
                .pos
                .iter()
                .map(|&axis| Tag::Double(axis))
                .collect(),
        ),
    );
    if let Some(source) = &vibration.source {
        tag.insert(SOURCE.to_owned(), Tag::from_uuid(source.uuid));
        if let Some(owner) = source.projectile_owner {
            tag.insert(PROJECTILE_OWNER.to_owned(), Tag::from_uuid(owner));
        }
    }
    Tag::Compound(tag)
}
