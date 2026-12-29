use std::rc::Rc;

use calcite_world::RuleValue;

use super::super::Game;
use super::environments::{EnvironmentDef, WeatherKind};
use crate::log;

const CLEAR_TIME: i32 = 100_000;
const RAIN_TIME: i32 = 100_000;

pub enum Activation {
    AllOf(Vec<Activation>),
    ClockTime {
        clock: usize,
        previous: i64,
    },
    Difficulty(u8),
    Functions {
        level: usize,
        teardown: Option<String>,
    },
    GameRules(Vec<(usize, RuleValue)>),
    Timelines {
        level: usize,
        previous: Box<crate::world::environment::Environment>,
    },
    Weather(WeatherKind),
    Unknown,
}

impl Game {
    pub(in crate::game) fn activate_environment(
        &mut self,
        definition: &EnvironmentDef,
        level: usize,
    ) -> Activation {
        match definition {
            EnvironmentDef::AllOf(definitions) => Activation::AllOf(
                definitions
                    .iter()
                    .map(|reference| match reference.definition() {
                        Some(definition) => self.activate_environment(&definition, level),
                        None => Activation::Unknown,
                    })
                    .collect(),
            ),
            EnvironmentDef::ClockTime { clock, time } => {
                match self.shared.world.clocks.id_of(clock) {
                    Some(id) => {
                        let previous = self.shared.world.clocks.state(id).total_ticks;
                        self.set_clock_ticks(id, i64::from(*time));
                        Activation::ClockTime {
                            clock: id,
                            previous,
                        }
                    }
                    None => Activation::Unknown,
                }
            }
            EnvironmentDef::Difficulty(difficulty) => {
                let previous = self.shared.difficulty();
                self.set_environment_difficulty(*difficulty);
                Activation::Difficulty(previous)
            }
            EnvironmentDef::Functions { setup, teardown } => {
                if let Some(function) = setup {
                    self.run_environment_function(level, function);
                }
                Activation::Functions {
                    level,
                    teardown: teardown.clone(),
                }
            }
            EnvironmentDef::GameRules(rules) => {
                let previous = rules
                    .iter()
                    .filter_map(|&(id, _)| self.shared.world.rules.get(id).map(|value| (id, value)))
                    .collect();
                for &(id, value) in rules {
                    self.set_game_rule(id, value);
                }
                Activation::GameRules(previous)
            }
            EnvironmentDef::Timelines(timelines) => {
                let world = &mut self.shared.world;
                let place = &mut world.levels[level];
                let replaced = crate::world::environment::Environment::with_extra_timelines(
                    place.dimension_type,
                    place.weather.can_have_weather,
                    timelines,
                );
                replaced.invalidate(&world.clocks);
                let previous = Box::new(std::mem::replace(&mut place.environment, replaced));
                Activation::Timelines { level, previous }
            }
            EnvironmentDef::Weather(kind) => {
                let weather = &self.shared.world.levels[level].weather;
                let previous = match (weather.is_thundering(), weather.is_raining()) {
                    (true, _) => WeatherKind::Thunder,
                    (false, true) => WeatherKind::Rain,
                    _ => WeatherKind::Clear,
                };
                self.apply_weather(*kind);
                Activation::Weather(previous)
            }
        }
    }

    pub(in crate::game) fn teardown_environment(&mut self, activation: Activation) {
        match activation {
            Activation::AllOf(activations) => {
                for activation in activations.into_iter().rev() {
                    self.teardown_environment(activation);
                }
            }
            Activation::ClockTime { clock, previous } => self.set_clock_ticks(clock, previous),
            Activation::Difficulty(previous) => self.set_environment_difficulty(previous),
            Activation::Functions { level, teardown } => {
                if let Some(function) = teardown {
                    self.run_environment_function(level, &function);
                }
            }
            Activation::GameRules(previous) => {
                for (id, value) in previous {
                    self.set_game_rule(id, value);
                }
            }
            Activation::Weather(previous) => {
                let weather = &mut self.shared.world.weather;
                weather.set(weather.clear_weather_time(), 0, 0, false, false);
                self.apply_weather(previous);
            }
            Activation::Timelines { level, previous } => {
                self.shared.world.levels[level].environment = *previous
            }
            Activation::Unknown => {}
        }
    }

    fn set_clock_ticks(&mut self, clock: usize, ticks: i64) {
        self.modify_clock(clock, |state| {
            state.total_ticks = ticks;
            state.partial_tick = 0.0;
        });
    }

    fn set_environment_difficulty(&mut self, difficulty: u8) {
        self.change_difficulty(difficulty);
    }

    fn apply_weather(&mut self, kind: WeatherKind) {
        let weather = &mut self.shared.world.weather;
        match kind {
            WeatherKind::Clear => weather.set(CLEAR_TIME, 0, 0, false, false),
            WeatherKind::Rain => weather.set(0, RAIN_TIME, RAIN_TIME, true, false),
            WeatherKind::Thunder => weather.set(0, RAIN_TIME, RAIN_TIME, true, true),
        }
    }

    fn run_environment_function(&mut self, level: usize, id: &str) {
        let Some(function) = self.functions.library.function(id).cloned() else {
            log::error(&format!("Test Batch failed for non-existent function {id}"));
            return;
        };
        let mut source = (*self.game_loop_source()).clone();
        source.level = level;
        self.execute_function(&function, Rc::new(source));
    }
}
