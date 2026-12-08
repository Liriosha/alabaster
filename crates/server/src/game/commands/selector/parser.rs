use calcite_brigadier::StringReader;
use calcite_java::character::utf16_len;
use calcite_java::mth::wrap_degrees;
use calcite_java::uuid::uuid_from_string;

use super::super::message::{CommandError, failure_at, string};
use super::suggestions::Suggest;
use super::{Bounds, EntitySelector, Filter, Order, PLAYER_TYPE};
use crate::physics::Aabb;

const MAX_NAME_LENGTH: usize = 16;
const DEFAULT_MIN_ROTATION: f32 = 0.0;
const DEFAULT_MAX_ROTATION: f32 = 359.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Limitation {
    #[default]
    None,
    Single,
    Multiple,
}

#[derive(Default)]
pub(super) struct InvertableState {
    state: Limitation,
    tags: Vec<String>,
}

impl InvertableState {
    pub(super) fn can_parse_any(&self) -> bool {
        self.state != Limitation::Single
    }

    pub(super) fn can_parse_element(&self, inverted: bool) -> bool {
        if inverted {
            self.state != Limitation::Single
        } else {
            self.state == Limitation::None
        }
    }

    pub(super) fn can_parse_any_tag(&self) -> bool {
        self.state != Limitation::Single
    }

    pub(super) fn can_parse_tag(&self, tag: &str) -> bool {
        self.can_parse_any_tag() && !self.tags.iter().any(|parsed| parsed == tag)
    }

    pub(super) fn mark_parsed_element(&mut self, inverted: bool) {
        self.state = if inverted {
            Limitation::Multiple
        } else {
            Limitation::Single
        };
    }

    pub(super) fn mark_parsed_tag(&mut self, tag: String) {
        self.state = Limitation::Multiple;
        self.tags.push(tag);
    }
}

pub struct SelectorParser<'r, 'a> {
    pub(super) reader: &'r mut StringReader<'a>,
    pub(super) allow_selectors: bool,
    pub(super) suggest: Suggest,
    pub(super) start_position: usize,
    pub(super) max_results: i32,
    pub(super) includes_entities: bool,
    pub(super) world_limited: bool,
    pub(super) distance: Option<Bounds<f64>>,
    pub(super) level: Option<Bounds<i32>>,
    pub(super) position: [Option<f64>; 3],
    pub(super) delta: [Option<f64>; 3],
    pub(super) rotation: [Option<Bounds<f32>>; 2],
    pub(super) filters: Vec<Filter>,
    pub(super) order: Order,
    pub(super) current_entity: bool,
    player_name: Option<String>,
    entity_uuid: Option<u128>,
    pub(super) entity_type: Option<String>,
    pub(super) name_option: InvertableState,
    pub(super) game_mode_option: InvertableState,
    pub(super) team_option: InvertableState,
    pub(super) type_option: InvertableState,
    pub(super) limited: bool,
    pub(super) sorted: bool,
    pub(super) scores: bool,
    pub(super) advancements: bool,
    uses_selectors: bool,
}

impl<'r, 'a> SelectorParser<'r, 'a> {
    pub fn new(reader: &'r mut StringReader<'a>, allow_selectors: bool) -> SelectorParser<'r, 'a> {
        SelectorParser {
            reader,
            allow_selectors,
            suggest: Suggest::Nothing,
            start_position: 0,
            max_results: 0,
            includes_entities: false,
            world_limited: false,
            distance: None,
            level: None,
            position: [None; 3],
            delta: [None; 3],
            rotation: [None; 2],
            filters: Vec::new(),
            order: Order::Arbitrary,
            current_entity: false,
            player_name: None,
            entity_uuid: None,
            entity_type: None,
            name_option: InvertableState::default(),
            game_mode_option: InvertableState::default(),
            team_option: InvertableState::default(),
            type_option: InvertableState::default(),
            limited: false,
            sorted: false,
            scores: false,
            advancements: false,
            uses_selectors: false,
        }
    }

    pub fn parse(mut self) -> Result<EntitySelector, CommandError> {
        self.read()?;
        self.finalize_filters();
        Ok(self.selector())
    }

    pub(super) fn read(&mut self) -> Result<(), CommandError> {
        self.start_position = self.reader.cursor();
        self.suggest = Suggest::NameOrSelector;
        if self.reader.peek() == Some('@') {
            if !self.allow_selectors {
                return Err(failure_at(
                    "argument.entity.selector.not_allowed",
                    Vec::new(),
                    self.reader,
                ));
            }
            self.reader.skip();
            self.parse_selector()
        } else {
            self.parse_name_or_uuid()
        }
    }

    fn selector(self) -> EntitySelector {
        let area = if self.delta.iter().all(Option::is_none) {
            self.distance
                .and_then(|distance| distance.max)
                .map(|range| Aabb::new([-range; 3], [range + 1.0; 3]))
        } else {
            let delta = self.delta.map(|delta| delta.unwrap_or(0.0));
            Some(Aabb::new(
                delta.map(|delta| delta.min(0.0)),
                delta.map(|delta| delta.max(0.0) + 1.0),
            ))
        };
        EntitySelector {
            max_results: self.max_results,
            includes_entities: self.includes_entities,
            current_entity: self.current_entity,
            world_limited: self.world_limited,
            filters: self.filters,
            range: self.distance,
            position: self.position,
            area,
            order: self.order,
            player_name: self.player_name,
            entity_uuid: self.entity_uuid,
            entity_type: self.entity_type,
            uses_selector: self.uses_selectors,
        }
    }

    fn finalize_filters(&mut self) {
        for (index, rotation) in self.rotation.iter().enumerate() {
            if let Some(bounds) = rotation {
                self.filters.push(Filter::Rotation {
                    pitch: index == 0,
                    min: wrap_degrees(bounds.min.unwrap_or(DEFAULT_MIN_ROTATION)),
                    max: wrap_degrees(bounds.max.unwrap_or(DEFAULT_MAX_ROTATION)),
                });
            }
        }
        if let Some(level) = self.level {
            self.filters.push(Filter::Level(level));
        }
    }

    fn parse_selector(&mut self) -> Result<(), CommandError> {
        self.uses_selectors = true;
        self.suggest = Suggest::Selector;
        let start = self.reader.cursor();
        let Some(kind) = self.reader.read() else {
            return Err(failure_at(
                "argument.entity.selector.missing",
                Vec::new(),
                self.reader,
            ));
        };
        let (max_results, includes_entities, order, players, alive) = match kind {
            'a' => (i32::MAX, false, Order::Arbitrary, true, false),
            'e' => (i32::MAX, true, Order::Arbitrary, false, true),
            'n' => (1, true, Order::Nearest, false, true),
            'p' => (1, false, Order::Nearest, true, false),
            'r' => (1, false, Order::Random, true, false),
            's' => (1, true, Order::Arbitrary, false, false),
            other => {
                self.reader.set_cursor(start);
                return Err(failure_at(
                    "argument.entity.selector.unknown",
                    vec![string(&format!("@{other}"))],
                    self.reader,
                ));
            }
        };
        self.max_results = max_results;
        self.includes_entities = includes_entities;
        self.order = order;
        self.current_entity = kind == 's';
        if players {
            self.entity_type = Some(PLAYER_TYPE.to_owned());
        }
        if alive {
            self.filters.push(Filter::Alive);
        }
        self.suggest = Suggest::OpenOptions;
        if self.reader.peek() == Some('[') {
            self.reader.skip();
            self.suggest = Suggest::OptionsKeyOrClose;
            self.parse_options()?;
        }
        Ok(())
    }

    fn parse_name_or_uuid(&mut self) -> Result<(), CommandError> {
        if self.reader.can_read() {
            self.suggest = Suggest::Name;
        }
        let start = self.reader.cursor();
        let name: String = self.reader.read_string()?;
        if let Some(uuid) = uuid_from_string(&name) {
            self.entity_uuid = Some(uuid);
            self.includes_entities = true;
        } else {
            if name.is_empty() || utf16_len(&name) > MAX_NAME_LENGTH {
                self.reader.set_cursor(start);
                return Err(failure_at(
                    "argument.entity.invalid",
                    Vec::new(),
                    self.reader,
                ));
            }
            self.includes_entities = false;
            self.player_name = Some(name);
        }
        self.max_results = 1;
        Ok(())
    }

    fn parse_options(&mut self) -> Result<(), CommandError> {
        self.suggest = Suggest::OptionsKey;
        self.reader.skip_whitespace();
        while self.reader.can_read() && self.reader.peek() != Some(']') {
            self.reader.skip_whitespace();
            let start = self.reader.cursor();
            let key: String = self.reader.read_string()?;
            let option = self.option(&key, start)?;
            self.reader.skip_whitespace();
            if self.reader.peek() != Some('=') {
                self.reader.set_cursor(start);
                return Err(failure_at(
                    "argument.entity.options.valueless",
                    vec![string(&key)],
                    self.reader,
                ));
            }
            self.reader.skip();
            self.reader.skip_whitespace();
            self.suggest = Suggest::Nothing;
            self.apply(option)?;
            self.reader.skip_whitespace();
            self.suggest = Suggest::OptionsNextOrClose;
            if self.reader.can_read() {
                if self.reader.peek() != Some(',') {
                    if self.reader.peek() != Some(']') {
                        return Err(failure_at(
                            "argument.entity.options.unterminated",
                            Vec::new(),
                            self.reader,
                        ));
                    }
                    break;
                }
                self.reader.skip();
                self.suggest = Suggest::OptionsKey;
            }
        }
        if !self.reader.can_read() {
            return Err(failure_at(
                "argument.entity.options.unterminated",
                Vec::new(),
                self.reader,
            ));
        }
        self.reader.skip();
        self.suggest = Suggest::Nothing;
        Ok(())
    }

    pub(super) fn should_invert(&mut self) -> bool {
        self.skip_marker('!')
    }

    pub(super) fn is_tag(&mut self) -> bool {
        self.skip_marker('#')
    }

    fn skip_marker(&mut self, marker: char) -> bool {
        self.reader.skip_whitespace();
        if self.reader.peek() != Some(marker) {
            return false;
        }
        self.reader.skip();
        self.reader.skip_whitespace();
        true
    }

    pub(super) fn rollback(&mut self, start: usize, key: &str, name: &str) -> CommandError {
        self.reader.set_cursor(start);
        failure_at(key, vec![string(name)], self.reader)
    }
}
