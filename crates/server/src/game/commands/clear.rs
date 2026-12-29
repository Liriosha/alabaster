use calcite_items::ItemTest;
use calcite_nbt::Tag;

use super::super::text::Text;
use super::super::{Game, Listener};
use super::arguments::{entity, integer, item_predicate};
use super::give::broadcast_inventory;
use super::message::{CommandError, failure};
use super::scoreboard::Tracker;
use super::{Ctx, Executor};
use crate::messages::ConnectionId;

const TARGETS: &str = "targets";
const ITEM: &str = "item";
const MAX_COUNT: &str = "maxCount";
const UNLIMITED: i32 = -1;

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("clear", clear_self),
    ("clear targets", clear_targets),
    ("clear targets item", clear_matching),
    ("clear targets item maxCount", clear_counted),
];

fn clear_self(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let target = game.player_or_error(&context.source)?;
    clear(
        game,
        context,
        &[target],
        &ItemTest::AllOf(Vec::new()),
        UNLIMITED,
    )
}

fn clear_targets(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let targets = game.get_players(entity(context, TARGETS), &context.source)?;
    clear(
        game,
        context,
        &targets,
        &ItemTest::AllOf(Vec::new()),
        UNLIMITED,
    )
}

fn clear_matching(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let targets = game.get_players(entity(context, TARGETS), &context.source)?;
    clear(
        game,
        context,
        &targets,
        item_predicate(context, ITEM),
        UNLIMITED,
    )
}

fn clear_counted(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let targets = game.get_players(entity(context, TARGETS), &context.source)?;
    clear(
        game,
        context,
        &targets,
        item_predicate(context, ITEM),
        integer(context, MAX_COUNT),
    )
}

fn clear(
    game: &mut Game,
    context: &Ctx,
    targets: &[ConnectionId],
    test: &ItemTest,
    max: i32,
) -> Result<i32, CommandError> {
    let counting = max == 0;
    let mut tracker = Tracker::default();
    for &target in targets {
        let Some(peer) = game.peers.get_mut(&target) else {
            continue;
        };
        let Listener::Play(player) = &mut peer.listener else {
            continue;
        };
        let count = player.clear_items(test, counting, max, &peer.commands, &game.shared);
        if !counting {
            broadcast_inventory(game, target);
            if let Some(peer) = game.peers.get_mut(&target)
                && let Listener::Play(player) = &mut peer.listener
            {
                player.crafting_changed(&peer.commands, &game.shared);
            }
        }
        if let Some(player) = game.player(target) {
            tracker.track_with(|| player.display_component(&game.scoreboard), count);
        }
    }
    if tracker.total() == 0 {
        return Err(tracker.dispatch(
            true,
            |player, _| failure("clear.failed.single", vec![player]),
            |count, _| failure("clear.failed.multiple", vec![Tag::Int(count)]),
        ));
    }
    let prefix = if counting {
        "commands.clear.test"
    } else {
        "commands.clear.success"
    };
    Ok(tracker.feedback(
        game,
        context,
        false,
        |player, total| {
            Text::translatable(&format!("{prefix}.single"), vec![Tag::Int(total), player])
                .into_tag()
        },
        |count, total| {
            Text::translatable(
                &format!("{prefix}.multiple"),
                vec![Tag::Int(total), Tag::Int(count)],
            )
            .into_tag()
        },
    ))
}
