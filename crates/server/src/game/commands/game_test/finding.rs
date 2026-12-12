use calcite_nbt::Tag;

use super::super::super::Game;
use super::super::super::gametest::{
    GameTestInfo, RetryOptions, TestBox, TestInstanceDef, find_nearest_test, find_test_blocks,
    looked_at_test, test_instance, test_instance_at,
};
use super::super::super::play::body::view_vector;
use super::super::super::text::Text;
use super::super::message::{CommandError, runtime_exception, string as string_tag};
use super::super::source::Source;
use super::super::target::Target;
use crate::world::blocks::Pos;

const ILLEGAL_ARGUMENT: &str = "java.lang.IllegalArgumentException";
const NULL_POINTER: &str = "java.lang.NullPointerException";
const NO_PLAYER_CAMERA: &str = "Cannot invoke \"net.minecraft.server.level.ServerPlayer.getCamera()\" because the return value of \"net.minecraft.commands.CommandSourceStack.getPlayer()\" is null";

pub const NEARBY_RADIUS: i32 = 15;
pub const FULL_RADIUS: i32 = 250;

pub type GlobalPos = (usize, Pos);

pub enum Finder {
    Nearest,
    Nearby,
    LookedAt,
    Radius(i32),
    Selected(Vec<String>),
    Failed(bool),
}

pub fn source_block(source: &Source) -> Pos {
    source.position.map(|axis| axis.floor() as i32)
}

pub fn find_positions(
    game: &mut Game,
    source: &Source,
    finder: &Finder,
) -> Result<Vec<GlobalPos>, CommandError> {
    let center = source_block(source);
    let camera = match finder {
        Finder::LookedAt => {
            let Some(player) = game.source_player(source) else {
                return Err(runtime_exception(NULL_POINTER, NO_PLAYER_CAMERA.to_owned()));
            };
            let camera = game
                .player(player)
                .and_then(|player| player.camera())
                .and_then(|camera| game.view(camera));
            let camera = camera
                .or_else(|| game.view(Target::Player(player)))
                .expect("the source player is in game");
            let [y_rot, x_rot] = camera.rotation();
            Some((
                camera.anchor_position(&game.shared, true),
                view_vector(x_rot, y_rot),
            ))
        }
        _ => None,
    };
    let level = &mut game.shared.world.levels[source.level];
    let found = match finder {
        Finder::Nearest => find_nearest_test(level, center, NEARBY_RADIUS)
            .into_iter()
            .collect(),
        Finder::Nearby => find_test_blocks(level, center, FULL_RADIUS),
        Finder::Radius(radius) => find_test_blocks(level, center, *radius),
        Finder::Selected(_) | Finder::Failed(_) => Vec::new(),
        Finder::LookedAt => camera
            .and_then(|(eye, look)| looked_at_test(level, center, eye, look))
            .into_iter()
            .collect(),
    };
    for &pos in &found {
        level.load_chunk_at(pos);
    }
    Ok(found.into_iter().map(|pos| (source.level, pos)).collect())
}

pub fn find_tests(game: &Game, finder: &Finder) -> Vec<TestInstanceDef> {
    match finder {
        Finder::Selected(ids) => ids.iter().filter_map(|id| test_instance(id)).collect(),
        Finder::Failed(only_required) => game
            .game_tests
            .failed()
            .iter()
            .filter_map(|id| test_instance(id))
            .filter(|test| !only_required || test.required)
            .collect(),
        _ => Vec::new(),
    }
}

pub fn test_name(id: Option<&str>) -> Tag {
    match id {
        Some(id) => string_tag(id),
        None => Text::translatable("test_instance_block.invalid_test", Vec::new()).into_tag(),
    }
}

pub fn verify_structure_exists(game: &Game, source: &Source, structure: &str) -> bool {
    if game.shared.world.templates.lock().get(structure).is_some() {
        return true;
    }
    let failure = Text::translatable(
        "commands.test.error.structure_not_found",
        vec![string_tag(structure)],
    );
    game.send_failure(source, failure.into_tag());
    false
}

pub fn create_game_test_info(
    game: &Game,
    source: &Source,
    (level, pos): GlobalPos,
    retry: RetryOptions,
) -> Option<GameTestInfo> {
    let Some(instance) = test_instance_at(&game.shared.world.levels[level], pos) else {
        let failure = Text::translatable(
            "commands.test.error.test_instance_not_found.position",
            pos.map(Tag::Int).to_vec(),
        );
        game.send_failure(source, failure.into_tag());
        return None;
    };
    let id = instance.data.test.as_deref();
    let Some(test) = id.and_then(test_instance) else {
        let failure =
            Text::translatable("commands.test.error.non_existant_test", vec![test_name(id)]);
        game.send_failure(source, failure.into_tag());
        return None;
    };
    let rotation = TestBox::of(pos, instance).rotation;
    let structure = test.structure.clone();
    let mut info = GameTestInfo::new(test, rotation, level, retry);
    info.block = Some(pos);
    verify_structure_exists(game, source, &structure).then_some(info)
}

fn rotation_for_steps(steps: i32) -> Result<usize, CommandError> {
    match steps {
        0..=3 => Ok(steps as usize),
        _ => Err(runtime_exception(
            ILLEGAL_ARGUMENT,
            format!("rotationSteps must be a value from 0-3. Got value {steps}"),
        )),
    }
}

pub fn selected_infos(
    game: &Game,
    source: &Source,
    tests: Vec<TestInstanceDef>,
    retry: RetryOptions,
    rotation_steps: i32,
) -> Result<Vec<GameTestInfo>, CommandError> {
    let mut infos = Vec::new();
    for test in tests {
        if !verify_structure_exists(game, source, &test.structure) {
            continue;
        }
        let Some(level) = game.shared.world.level_index(&test.dimension) else {
            let failure = Text::literal(&format!(
                "Could not resolve level for dimension: {}",
                test.dimension
            ));
            game.send_failure(source, failure.into_tag());
            continue;
        };
        infos.push(GameTestInfo::new(
            test,
            rotation_for_steps(rotation_steps)?,
            level,
            retry,
        ));
    }
    Ok(infos)
}
