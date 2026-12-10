use std::borrow::Cow;
use std::rc::Rc;

use calcite_nbt::Tag;

use super::super::super::scoreboard::{Holder, Objective};
use super::super::arguments::{double, identifier, nbt_path};
use super::super::bossbar::bar;
use super::super::data::Accessor;
use super::super::execution::Sink;
use super::super::message::CommandError;
use super::super::nbt_path::NbtPath;
use super::super::scoreboard::read_only_failure;
use super::super::source::Sources;
use super::super::{Ctx, Modifier};
use crate::game::Game;

const TARGET: &str = "target";
const TARGETS: &str = "targets";
const OBJECTIVE: &str = "objective";
const PATH: &str = "path";
const SCALE: &str = "scale";
const ID: &str = "id";
const HOLDERS: [&str; 3] = ["block", "entity", "storage"];
const INT: usize = 0;
const FLOAT: usize = 1;
const SHORT: usize = 2;
const LONG: usize = 3;
const DOUBLE: usize = 4;
const BYTE: usize = 5;
const NUMBERS: [(&str, Modifier, Modifier); 6] = [
    ("int", store::<true, INT>, store::<false, INT>),
    ("float", store::<true, FLOAT>, store::<false, FLOAT>),
    ("short", store::<true, SHORT>, store::<false, SHORT>),
    ("long", store::<true, LONG>, store::<false, LONG>),
    ("double", store::<true, DOUBLE>, store::<false, DOUBLE>),
    ("byte", store::<true, BYTE>, store::<false, BYTE>),
];

#[derive(Debug, Clone)]
pub enum Store {
    Data(DataStore),
    Score {
        result: bool,
        holders: Vec<Holder>,
        objective: Objective,
        serial: Option<u64>,
    },
    BossBar {
        result: bool,
        id: String,
        into_value: bool,
    },
}

#[derive(Debug, Clone)]
pub struct DataStore {
    result: bool,
    accessor: Accessor,
    path: NbtPath,
    number: usize,
    scale: f64,
}

impl DataStore {
    fn tag(&self, success: bool, result: i32) -> Tag {
        let value = if self.result {
            result
        } else {
            i32::from(success)
        };
        let scaled = f64::from(value) * self.scale;
        match self.number {
            INT => Tag::Int(scaled as i32),
            FLOAT => Tag::Float(scaled as f32),
            SHORT => Tag::Short(scaled as i32 as i16),
            LONG => Tag::Long(scaled as i64),
            DOUBLE => Tag::Double(scaled),
            _ => Tag::Byte(scaled as i32 as i8),
        }
    }
}

pub fn modifiers() -> Vec<(String, Modifier)> {
    let mut list = Vec::new();
    for holder in HOLDERS {
        for (number, result, success) in NUMBERS {
            list.push((
                format!("execute store result {holder} target path {number} scale"),
                result,
            ));
            list.push((
                format!("execute store success {holder} target path {number} scale"),
                success,
            ));
        }
    }
    list.push((
        "execute store result score targets objective".to_owned(),
        store_score::<true>,
    ));
    list.push((
        "execute store success score targets objective".to_owned(),
        store_score::<false>,
    ));
    list.push((
        "execute store result bossbar id value".to_owned(),
        store_bar::<true, true>,
    ));
    list.push((
        "execute store result bossbar id max".to_owned(),
        store_bar::<true, false>,
    ));
    list.push((
        "execute store success bossbar id value".to_owned(),
        store_bar::<false, true>,
    ));
    list.push((
        "execute store success bossbar id max".to_owned(),
        store_bar::<false, false>,
    ));
    list
}

fn store_bar<const RESULT: bool, const VALUE: bool>(
    game: &mut Game,
    context: &Ctx,
) -> Result<Sources, CommandError> {
    bar(game, context)?;
    let store = Store::BossBar {
        result: RESULT,
        id: identifier(context, ID).to_owned(),
        into_value: VALUE,
    };
    let mut source = (*context.source).clone();
    source.callback = source.callback.then(Sink::Store(store));
    Ok(smallvec::smallvec![Rc::new(source)])
}

fn store_score<const RESULT: bool>(
    game: &mut Game,
    context: &Ctx,
) -> Result<Sources, CommandError> {
    let holders = game.score_holders(context, TARGETS, true)?;
    let objective = game.objective_named(context, OBJECTIVE)?.clone();
    let store = Store::Score {
        result: RESULT,
        holders,
        serial: game.scoreboard.objective_serial(&objective.name),
        objective,
    };
    let mut source = (*context.source).clone();
    source.callback = source.callback.then(Sink::Store(store));
    Ok(smallvec::smallvec![Rc::new(source)])
}

fn store<const RESULT: bool, const NUMBER: usize>(
    game: &mut Game,
    context: &Ctx,
) -> Result<Sources, CommandError> {
    let store = Store::Data(DataStore {
        result: RESULT,
        accessor: game.accessor(context, TARGET)?,
        path: nbt_path(context, PATH).clone(),
        number: NUMBER,
        scale: double(context, SCALE),
    });
    let mut source = (*context.source).clone();
    source.callback = source.callback.then(Sink::Store(store));
    Ok(smallvec::smallvec![Rc::new(source)])
}

impl Game {
    pub(in crate::game) fn store_result(
        &mut self,
        store: &Store,
        success: bool,
        result: i32,
    ) -> Result<(), CommandError> {
        match store {
            Store::Data(store) => {
                let value = store.tag(success, result);
                let stored = self.change_data(
                    &store.accessor,
                    (Some(&store.path), false),
                    store.path.children_only(),
                    |data| store.path.set(data, Cow::Owned(value)).map(|_| 1),
                );
                if let Err(error) = stored
                    && error.message.exception.is_some()
                {
                    return Err(error);
                }
            }
            Store::Score {
                result: stores_result,
                holders,
                objective,
                serial,
            } => {
                let value = if *stores_result {
                    result
                } else {
                    i32::from(success)
                };
                let mut packets = Vec::new();
                let current = self.scoreboard.objective_serial(&objective.name) == *serial;
                let stored = holders.iter().try_for_each(|holder| match serial {
                    Some(serial) if !current => self
                        .scoreboard
                        .set_orphan(holder, *serial, objective, value),
                    _ => self.scoreboard.access(holder, &objective.name, false).set(
                        &mut self.scoreboard,
                        value,
                        &mut packets,
                    ),
                });
                self.scoreboard_packets(packets);
                stored.map_err(read_only_failure)?;
            }
            Store::BossBar {
                result: stores_result,
                id,
                into_value,
            } => {
                let value = if *stores_result {
                    result
                } else {
                    i32::from(success)
                };
                let mut out = Vec::new();
                self.boss_bars.change(id, |bar| {
                    if *into_value {
                        bar.set_value(value, &mut out);
                    } else {
                        bar.set_max(value, &mut out);
                    }
                });
                self.deliver_boss_bar_packets(out);
            }
        }
        Ok(())
    }
}
