use calcite_nbt::Tag;

use super::super::play::{MAIN_HAND, OFF_HAND, SwingAnimation};
use super::super::text::Text;
use super::super::{Game, Listener};
use super::arguments::{entity, integer, swing_animation};
use super::message::{CommandError, failure};
use super::scoreboard::Tracker;
use super::{Ctx, Executor, Target};

const TARGETS: &str = "targets";
const ANIMATION: &str = "animation";
const DURATION: &str = "duration";

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("swing", swing_self),
    ("swing targets", swing_targets::<MAIN_HAND>),
    ("swing targets mainhand", swing_targets::<MAIN_HAND>),
    ("swing targets offhand", swing_targets::<OFF_HAND>),
    (
        "swing targets mainhand animation",
        swing_animated::<MAIN_HAND, false>,
    ),
    (
        "swing targets offhand animation",
        swing_animated::<OFF_HAND, false>,
    ),
    (
        "swing targets mainhand animation duration",
        swing_animated::<MAIN_HAND, true>,
    ),
    (
        "swing targets offhand animation duration",
        swing_animated::<OFF_HAND, true>,
    ),
];

fn swing_self(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let target = game.entity_or_error(&context.source)?;
    swing(game, context, &[target], MAIN_HAND, SwingAnimation::DEFAULT)
}

fn swing_targets<const HAND: i32>(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let targets = game.get_entities(entity(context, TARGETS), &context.source)?;
    swing(game, context, &targets, HAND, SwingAnimation::DEFAULT)
}

fn swing_animated<const HAND: i32, const TIMED: bool>(
    game: &mut Game,
    context: &Ctx,
) -> Result<i32, CommandError> {
    let targets = game.get_entities(entity(context, TARGETS), &context.source)?;
    let animation = SwingAnimation {
        kind: swing_animation(context, ANIMATION),
        duration: if TIMED {
            integer(context, DURATION)
        } else {
            SwingAnimation::DEFAULT.duration
        },
    };
    swing(game, context, &targets, HAND, animation)
}

fn swing(
    game: &mut Game,
    context: &Ctx,
    targets: &[Target],
    hand: i32,
    animation: SwingAnimation,
) -> Result<i32, CommandError> {
    let mut tracker = Tracker::default();
    for &target in targets {
        match target {
            Target::Player(id) => {
                let Some(peer) = game.peers.get_mut(&id) else {
                    continue;
                };
                let Listener::Play(player) = &mut peer.listener else {
                    continue;
                };
                player.swing(&peer.commands, hand, animation);
            }
            Target::Entity(level, id) => {
                if !game.swing_mob(level, id, hand, animation) {
                    continue;
                }
            }
        }
        if let Some(view) = game.view(target) {
            tracker.track_with(|| view.display_component(game), 1);
        }
    }
    if tracker.nonzero_count() == 0 {
        return Err(failure("commands.swing.failed.notliving", Vec::new()));
    }
    Ok(tracker.feedback(
        game,
        context,
        false,
        |player, _| message("commands.swing.success.single", vec![player]),
        |count, _| message("commands.swing.success.multiple", vec![Tag::Int(count)]),
    ))
}

fn message(key: &str, args: Vec<Tag>) -> Tag {
    Text::translatable(key, args).into_tag()
}
