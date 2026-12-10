use calcite_nbt::Tag;

use super::super::arguments::{
    dimension, entity, float_range, identifier, int_range, loot_argument, nbt_path, position,
};
use super::super::message::{CommandError, failure};
use super::super::stopwatch::elapsed_seconds;
use super::super::{Ctx, Executor, Filter, Modifier};
use super::COMPARISONS;
use calcite_loot::EntityParams;

use crate::game::Game;
use crate::game::text::Text;
use crate::world::chunk_map::FullStatus;

pub const PASS: &str = "commands.execute.conditional.pass";
pub const PASS_COUNT: &str = "commands.execute.conditional.pass_count";
pub const FAIL: &str = "commands.execute.conditional.fail";
pub const FAIL_COUNT: &str = "commands.execute.conditional.fail_count";
pub const POS: &str = "pos";
const DIMENSION: &str = "dimension";
const ENTITIES: &str = "entities";
const ID: &str = "id";
const RANGE: &str = "range";
const SOURCE: &str = "source";
const PATH: &str = "path";
const TARGET: &str = "target";
const TARGET_OBJECTIVE: &str = "targetObjective";
const SOURCE_OBJECTIVE: &str = "sourceObjective";
const PREDICATE: &str = "predicate";

pub trait Condition {
    const COUNTED: bool;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError>;

    fn holds(game: &mut Game, context: &Ctx) -> Result<bool, CommandError> {
        Ok(Self::count(game, context)? > 0)
    }
}

struct Loaded;
struct Dimension;
struct Entities;
struct Stopwatch;
struct Data;
struct Predicate;

impl Condition for Loaded {
    const COUNTED: bool = false;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
        let source = &context.source;
        let [x, _, z] = position(context, POS).block_pos(source);
        let chunk_map = &game.shared.world.levels[source.level].chunk_map;
        let chunk = (x >> 4, z >> 4);
        let ticking =
            chunk_map.is_full(chunk) && chunk_map.full_status(chunk) == FullStatus::EntityTicking;
        Ok(i32::from(
            ticking
                && game.entities[source.level]
                    .entities_loaded()
                    .contains(&chunk),
        ))
    }
}

impl Condition for Dimension {
    const COUNTED: bool = false;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
        let level = dimension(&game.shared.world, context, DIMENSION)?;
        Ok(i32::from(level == context.source.level))
    }
}

impl Condition for Entities {
    const COUNTED: bool = true;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
        let selector = entity(context, ENTITIES);
        if let Some(current) = game.find_current(selector, &context.source) {
            return Ok(i32::from(current?.is_some()));
        }
        Ok(game.find_entities(selector, &context.source)?.len() as i32)
    }

    fn holds(game: &mut Game, context: &Ctx) -> Result<bool, CommandError> {
        let selector = entity(context, ENTITIES);
        if let Some(current) = game.find_current(selector, &context.source) {
            return Ok(current?.is_some());
        }
        game.any_entity(selector, &context.source)
    }
}

impl Condition for Stopwatch {
    const COUNTED: bool = false;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
        let elapsed = elapsed_seconds(game, identifier(context, ID))?;
        Ok(i32::from(float_range(context, RANGE).matches(elapsed)))
    }
}

impl Condition for Data {
    const COUNTED: bool = true;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
        let accessor = game.accessor(context, SOURCE)?;
        game.load_data(&accessor);
        let path = nbt_path(context, PATH);
        Ok(game.count_matching_data(&accessor, path) as i32)
    }
}

impl Condition for Predicate {
    const COUNTED: bool = false;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
        let argument = loot_argument(context, PREDICATE);
        let facts = || {
            context
                .source
                .entity
                .and_then(|target| game.loot_facts(target))
        };
        let this = match argument.predicate().reads_entity() {
            false => None,
            true => match argument.name().and_then(calcite_loot::predicate_reads) {
                Some(reads) => calcite_loot::with_reads(reads, facts),
                None => facts(),
            },
        };
        let this = this.map(|this| EntityParams {
            this,
            ..EntityParams::default()
        });
        let level = &mut game.shared.world.levels[context.source.level];
        Ok(i32::from(level.holds(
            argument.predicate(),
            context.source.position,
            this.as_ref(),
        )))
    }
}

struct ScoreComparison<const OPERATOR: usize>;
struct ScoreMatches;

impl<const OPERATOR: usize> Condition for ScoreComparison<OPERATOR> {
    const COUNTED: bool = false;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
        let target = game.score_holder_name(context, TARGET)?;
        let target_objective = game.objective_named(context, TARGET_OBJECTIVE)?;
        let source = game.score_holder_name(context, SOURCE)?;
        let source_objective = game.objective_named(context, SOURCE_OBJECTIVE)?;
        let a = game
            .scoreboard
            .score_keyed(target.key(), target_objective)
            .map(|score| score.value);
        let b = game
            .scoreboard
            .score_keyed(source.key(), source_objective)
            .map(|score| score.value);
        let (Some(a), Some(b)) = (a, b) else {
            return Ok(0);
        };
        let passed = match OPERATOR {
            0 => a == b,
            1 => a < b,
            2 => a <= b,
            3 => a > b,
            _ => a >= b,
        };
        Ok(i32::from(passed))
    }
}

impl Condition for ScoreMatches {
    const COUNTED: bool = false;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
        let target = game.score_holder_name(context, TARGET)?;
        let objective = game.objective_named(context, TARGET_OBJECTIVE)?;
        let score = game.scoreboard.score_keyed(target.key(), objective);
        Ok(i32::from(score.is_some_and(|score| {
            int_range(context, RANGE).matches(score.value)
        })))
    }
}

pub struct Conditions {
    pub executors: Vec<(String, Executor)>,
    pub modifiers: Vec<(String, Modifier)>,
    pub filters: Vec<(String, Filter)>,
}

impl Conditions {
    pub fn add<C: Condition>(&mut self, path: &str) {
        self.executors
            .push((format!("execute if {path}"), check::<C, true>));
        self.executors
            .push((format!("execute unless {path}"), check::<C, false>));
        self.filters
            .push((format!("execute if {path}"), passes::<C, true>));
        self.filters
            .push((format!("execute unless {path}"), passes::<C, false>));
    }
}

pub fn conditions() -> Conditions {
    let mut conditions = Conditions {
        executors: Vec::new(),
        modifiers: Vec::new(),
        filters: Vec::new(),
    };
    conditions.add::<Loaded>("loaded pos");
    conditions.add::<Dimension>("dimension dimension");
    conditions.add::<Entities>("entity entities");
    conditions.add::<Stopwatch>("stopwatch id range");
    conditions.add::<Data>("data block source path");
    conditions.add::<Data>("data entity source path");
    conditions.add::<Data>("data storage source path");
    conditions.add::<Predicate>("predicate predicate");
    let comparison =
        |operator: &str| format!("score target targetObjective {operator} source sourceObjective");
    conditions.add::<ScoreComparison<0>>(&comparison(COMPARISONS[0]));
    conditions.add::<ScoreComparison<1>>(&comparison(COMPARISONS[1]));
    conditions.add::<ScoreComparison<2>>(&comparison(COMPARISONS[2]));
    conditions.add::<ScoreComparison<3>>(&comparison(COMPARISONS[3]));
    conditions.add::<ScoreComparison<4>>(&comparison(COMPARISONS[4]));
    conditions.add::<ScoreMatches>("score target targetObjective matches range");
    super::blocks::add(&mut conditions);
    super::items::add(&mut conditions);
    conditions
}

fn passes<C: Condition, const EXPECTED: bool>(
    game: &mut Game,
    context: &Ctx,
) -> Result<bool, CommandError> {
    Ok(C::holds(game, context)? == EXPECTED)
}

fn check<C: Condition, const EXPECTED: bool>(
    game: &mut Game,
    context: &Ctx,
) -> Result<i32, CommandError> {
    let count = C::count(game, context)?;
    let passed = count > 0;
    if passed != EXPECTED {
        return Err(match (C::COUNTED, EXPECTED) {
            (true, false) => failure(FAIL_COUNT, vec![Tag::Int(count)]),
            _ => failure(FAIL, Vec::new()),
        });
    }
    let (message, result) = match (C::COUNTED, EXPECTED) {
        (true, true) => (Text::translatable(PASS_COUNT, vec![Tag::Int(count)]), count),
        _ => (Text::translatable(PASS, Vec::new()), 1),
    };
    game.send_success(&context.source, || message.into_tag(), false);
    Ok(result)
}
