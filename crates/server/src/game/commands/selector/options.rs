use calcite_brigadier::StringReader;
use calcite_data::registry;

use super::super::arguments::{GAME_MODES, parse_compound, read_identifier};
use super::super::bounds::{Bounds, doubles, float_degrees, ints};
use super::super::message::{CommandError, failure_at};
use super::parser::SelectorParser;
use super::suggestions::Suggest;
use super::{ENTITY_TYPES, Expectation, Filter, Order, PLAYER_TYPE};
use crate::game::scoreboard::HashedName;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SelectorOption {
    Name,
    Distance,
    Level,
    Coordinate(usize),
    Delta(usize),
    Rotation(usize),
    Limit,
    Sort,
    GameMode,
    Team,
    Type,
    Tag,
    Nbt,
    Scores,
    Advancements,
    Predicate,
}

pub(super) const OPTIONS: [(&str, SelectorOption); 21] = [
    ("name", SelectorOption::Name),
    ("distance", SelectorOption::Distance),
    ("level", SelectorOption::Level),
    ("x", SelectorOption::Coordinate(0)),
    ("y", SelectorOption::Coordinate(1)),
    ("z", SelectorOption::Coordinate(2)),
    ("dx", SelectorOption::Delta(0)),
    ("dy", SelectorOption::Delta(1)),
    ("dz", SelectorOption::Delta(2)),
    ("x_rotation", SelectorOption::Rotation(0)),
    ("y_rotation", SelectorOption::Rotation(1)),
    ("limit", SelectorOption::Limit),
    ("sort", SelectorOption::Sort),
    ("gamemode", SelectorOption::GameMode),
    ("team", SelectorOption::Team),
    ("type", SelectorOption::Type),
    ("tag", SelectorOption::Tag),
    ("nbt", SelectorOption::Nbt),
    ("scores", SelectorOption::Scores),
    ("advancements", SelectorOption::Advancements),
    ("predicate", SelectorOption::Predicate),
];

impl SelectorOption {
    fn named(key: &str) -> Option<SelectorOption> {
        OPTIONS
            .iter()
            .find(|(name, _)| *name == key)
            .map(|&(_, option)| option)
    }
}

impl SelectorParser<'_, '_> {
    pub(super) fn option(
        &mut self,
        key: &str,
        start: usize,
    ) -> Result<SelectorOption, CommandError> {
        let Some(option) = SelectorOption::named(key) else {
            return Err(self.rollback(start, "argument.entity.options.unknown", key));
        };
        if !self.can_use(option) {
            return Err(self.rollback(start, "argument.entity.options.inapplicable", key));
        }
        Ok(option)
    }

    pub(super) fn can_use(&self, option: SelectorOption) -> bool {
        match option {
            SelectorOption::Name => self.name_option.can_parse_any(),
            SelectorOption::Distance => self.distance.is_none(),
            SelectorOption::Level => self.level.is_none(),
            SelectorOption::Coordinate(axis) => self.position[axis].is_none(),
            SelectorOption::Delta(axis) => self.delta[axis].is_none(),
            SelectorOption::Rotation(axis) => self.rotation[axis].is_none(),
            SelectorOption::Limit => !self.current_entity && !self.limited,
            SelectorOption::Sort => !self.current_entity && !self.sorted,
            SelectorOption::GameMode => self.game_mode_option.can_parse_any(),
            SelectorOption::Team => self.team_option.can_parse_any(),
            SelectorOption::Type => self.type_option.can_parse_any(),
            SelectorOption::Tag | SelectorOption::Nbt | SelectorOption::Predicate => true,
            SelectorOption::Scores => !self.scores,
            SelectorOption::Advancements => !self.advancements,
        }
    }

    pub(super) fn apply(&mut self, option: SelectorOption) -> Result<(), CommandError> {
        let start = self.reader.cursor();
        match option {
            SelectorOption::Name => {
                let inverted = self.should_invert();
                let name: String = self.reader.read_string()?;
                if !self.name_option.can_parse_element(inverted) {
                    return Err(self.rollback(
                        start,
                        "argument.entity.options.inapplicable",
                        "name",
                    ));
                }
                self.name_option.mark_parsed_element(inverted);
                self.filters.push(Filter::Name { name, inverted });
            }
            SelectorOption::Distance => {
                let distance = doubles(self.reader)?;
                if distance.is_negative() {
                    self.reader.set_cursor(start);
                    return Err(failure_at(
                        "argument.entity.options.distance.negative",
                        Vec::new(),
                        self.reader,
                    ));
                }
                self.distance = Some(distance);
                self.world_limited = true;
            }
            SelectorOption::Level => {
                let level = ints(self.reader)?;
                if level.is_negative() {
                    self.reader.set_cursor(start);
                    return Err(failure_at(
                        "argument.entity.options.level.negative",
                        Vec::new(),
                        self.reader,
                    ));
                }
                self.level = Some(level);
                self.includes_entities = false;
            }
            SelectorOption::Coordinate(axis) => {
                self.world_limited = true;
                self.position[axis] = Some(self.reader.read_double()?);
            }
            SelectorOption::Delta(axis) => {
                self.world_limited = true;
                self.delta[axis] = Some(self.reader.read_double()?);
            }
            SelectorOption::Rotation(axis) => {
                self.rotation[axis] = Some(float_degrees(self.reader)?)
            }
            SelectorOption::Limit => {
                let count: i32 = self.reader.read_int()?;
                if count < 1 {
                    self.reader.set_cursor(start);
                    return Err(failure_at(
                        "argument.entity.options.limit.toosmall",
                        Vec::new(),
                        self.reader,
                    ));
                }
                self.max_results = count;
                self.limited = true;
            }
            SelectorOption::Sort => {
                let name = self.reader.read_unquoted_string();
                self.suggest = Suggest::Sort;
                self.order = match name {
                    "nearest" => Order::Nearest,
                    "furthest" => Order::Furthest,
                    "random" => Order::Random,
                    "arbitrary" => Order::Arbitrary,
                    _ => {
                        return Err(self.rollback(
                            start,
                            "argument.entity.options.sort.irreversible",
                            name,
                        ));
                    }
                };
                self.sorted = true;
            }
            SelectorOption::GameMode => self.game_mode(start)?,
            SelectorOption::Team => {
                let inverted = self.should_invert();
                let name = self.reader.read_unquoted_string().to_owned();
                if !self.team_option.can_parse_element(inverted) {
                    return Err(self.rollback(
                        start,
                        "argument.entity.options.inapplicable",
                        "team",
                    ));
                }
                self.filters.push(Filter::Team { name, inverted });
                self.team_option.mark_parsed_element(inverted);
            }
            SelectorOption::Type => self.entity_type(start)?,
            SelectorOption::Tag => {
                let inverted = self.should_invert();
                let tag = self.reader.read_unquoted_string().to_owned();
                self.filters.push(Filter::Tag { tag, inverted });
            }
            SelectorOption::Nbt => {
                let inverted = self.should_invert();
                let tag = parse_compound(self.reader)?;
                self.filters.push(Filter::Nbt { tag, inverted });
            }
            SelectorOption::Scores => {
                let expected = scores(self.reader)?;
                if !expected.is_empty() {
                    self.filters.push(Filter::Scores(
                        expected
                            .into_iter()
                            .map(|(name, range)| (HashedName::new(name), range))
                            .collect(),
                    ));
                }
                self.scores = true;
            }
            SelectorOption::Advancements => {
                let expected = advancements(self.reader)?;
                if !expected.is_empty() {
                    self.filters.push(Filter::Advancements(expected));
                    self.includes_entities = false;
                }
                self.advancements = true;
            }
            SelectorOption::Predicate => {
                let inverted = self.should_invert();
                let id = read_identifier(self.reader)?;
                self.filters.push(Filter::Predicate { id, inverted });
            }
        }
        Ok(())
    }

    fn game_mode(&mut self, start: usize) -> Result<(), CommandError> {
        self.suggest = Suggest::GameMode;
        let inverted = self.should_invert();
        if !self.game_mode_option.can_parse_element(inverted) {
            return Err(self.rollback(start, "argument.entity.options.inapplicable", "gamemode"));
        }
        let name = self.reader.read_unquoted_string();
        let Some(mode) = GAME_MODES.iter().position(|mode| *mode == name) else {
            return Err(self.rollback(start, "argument.entity.options.mode.invalid", name));
        };
        self.includes_entities = false;
        self.filters.push(Filter::GameMode {
            mode: mode as u8,
            inverted,
        });
        self.game_mode_option.mark_parsed_element(inverted);
        Ok(())
    }

    fn entity_type(&mut self, start: usize) -> Result<(), CommandError> {
        self.suggest = Suggest::Type;
        let inverted = self.should_invert();
        if self.is_tag() {
            if !self.type_option.can_parse_any_tag() {
                return Err(self.rollback(start, "argument.entity.options.inapplicable", "type"));
            }
            let tag = read_identifier(self.reader)?;
            if !self.type_option.can_parse_tag(&tag) {
                return Err(self.rollback(start, "argument.entity.options.inapplicable", "type"));
            }
            self.filters.push(Filter::TypeTag {
                tag: tag.clone(),
                inverted,
            });
            self.type_option.mark_parsed_tag(tag);
            return Ok(());
        }
        if !self.type_option.can_parse_element(inverted) {
            return Err(self.rollback(start, "argument.entity.options.inapplicable", "type"));
        }
        let id = read_identifier(self.reader)?;
        if registry(ENTITY_TYPES)
            .and_then(|types| types.id_of(&id))
            .is_none()
        {
            return Err(self.rollback(start, "argument.entity.options.type.invalid", &id));
        }
        if id == PLAYER_TYPE && !inverted {
            self.includes_entities = false;
        }
        self.filters.push(Filter::Type {
            id: id.clone(),
            inverted,
        });
        if !inverted {
            self.entity_type = Some(id);
        }
        self.type_option.mark_parsed_element(inverted);
        Ok(())
    }
}

fn scores(reader: &mut StringReader) -> Result<Vec<(String, Bounds<i32>)>, CommandError> {
    let mut expected = Vec::new();
    reader.expect('{')?;
    reader.skip_whitespace();
    while reader.can_read() && reader.peek() != Some('}') {
        reader.skip_whitespace();
        let objective = reader.read_unquoted_string().to_owned();
        reader.skip_whitespace();
        reader.expect('=')?;
        reader.skip_whitespace();
        let range = ints(reader)?;
        put(&mut expected, objective, range);
        reader.skip_whitespace();
        if reader.peek() == Some(',') {
            reader.skip();
        }
    }
    reader.expect('}')?;
    Ok(expected)
}

fn advancements(reader: &mut StringReader) -> Result<Vec<(String, Expectation)>, CommandError> {
    let mut expected: Vec<(String, Expectation)> = Vec::new();
    reader.expect('{')?;
    reader.skip_whitespace();
    while reader.can_read() && reader.peek() != Some('}') {
        reader.skip_whitespace();
        let name = read_identifier(reader)?;
        reader.skip_whitespace();
        reader.expect('=')?;
        reader.skip_whitespace();
        let expectation = if reader.peek() == Some('{') {
            Expectation::Criteria(criteria(reader)?)
        } else {
            Expectation::Done(reader.read_boolean()?)
        };
        put(&mut expected, name, expectation);
        reader.skip_whitespace();
        if reader.peek() == Some(',') {
            reader.skip();
        }
    }
    reader.expect('}')?;
    Ok(expected)
}

fn criteria(reader: &mut StringReader) -> Result<Vec<(String, bool)>, CommandError> {
    let mut progress: Vec<(String, bool)> = Vec::new();
    reader.skip_whitespace();
    reader.expect('{')?;
    reader.skip_whitespace();
    while reader.can_read() && reader.peek() != Some('}') {
        reader.skip_whitespace();
        let criterion = reader.read_unquoted_string().to_owned();
        reader.skip_whitespace();
        reader.expect('=')?;
        reader.skip_whitespace();
        let done = reader.read_boolean()?;
        put(&mut progress, criterion, done);
        reader.skip_whitespace();
        if reader.peek() == Some(',') {
            reader.skip();
        }
    }
    reader.skip_whitespace();
    reader.expect('}')?;
    reader.skip_whitespace();
    Ok(progress)
}

fn put<V>(map: &mut Vec<(String, V)>, key: String, value: V) {
    match map.iter_mut().find(|(existing, _)| *existing == key) {
        Some((_, slot)) => *slot = value,
        None => map.push((key, value)),
    }
}
