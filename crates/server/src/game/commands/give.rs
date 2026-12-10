use calcite_items::ItemStack;
use calcite_nbt::Tag;
use calcite_random::RandomSource;

use super::super::entities::Dropped;
use super::super::item_display::display_name;
use super::super::sounds::{PLAYERS, SoundEvent};
use super::super::text::Text;
use super::super::{Game, Listener};
use super::arguments::{create_stack, entity, integer, item};
use super::message::{CommandError, failure};
use super::{Ctx, Executor};
use crate::messages::ConnectionId;

const TARGETS: &str = "targets";
const ITEM: &str = "item";
const COUNT: &str = "count";
const MAX_ALLOWED_STACKS: i32 = 100;
const PICKUP_VOLUME: f32 = 0.2;
const PICKUP: SoundEvent = SoundEvent {
    name: "minecraft:entity.item.pickup",
    source: PLAYERS,
};

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("give targets item", give_one),
    ("give targets item count", give_counted),
];

fn give_one(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    give(game, context, 1)
}

fn give_counted(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    give(game, context, integer(context, COUNT))
}

pub fn broadcast_inventory(game: &mut Game, target: ConnectionId) {
    let Some(peer) = game.peers.get_mut(&target) else {
        return;
    };
    let Listener::Play(player) = &mut peer.listener else {
        return;
    };
    let mut announcements = Vec::new();
    player.broadcast_inventory(
        &peer.commands,
        &game.shared,
        &game.scoreboard,
        &mut announcements,
    );
    game.announce(target, &announcements);
}

fn give(game: &mut Game, context: &Ctx, count: i32) -> Result<i32, CommandError> {
    let input = item(context, ITEM);
    let targets = game.get_players(entity(context, TARGETS), &context.source)?;
    let prototype = create_stack(input, 1)?;
    let max_stack_size = prototype.max_stack_size();
    let max_allowed = max_stack_size * MAX_ALLOWED_STACKS;
    if count > max_allowed {
        return Err(failure(
            "commands.give.failed.toomanyitems",
            vec![Tag::Int(max_allowed), display_name(&prototype)],
        ));
    }
    for &target in &targets {
        let mut remaining = count;
        while remaining > 0 {
            let size = max_stack_size.min(remaining);
            remaining -= size;
            give_stack(game, target, &prototype, size);
        }
    }
    let shown = display_name(&prototype);
    Ok(game.send_tracked(
        &context.source,
        &targets,
        |name| {
            Text::translatable(
                "commands.give.success.single",
                vec![Tag::Int(count), shown.clone(), name],
            )
            .into_tag()
        },
        |players| {
            Text::translatable(
                "commands.give.success.multiple",
                vec![Tag::Int(count), shown.clone(), Tag::Int(players)],
            )
            .into_tag()
        },
    ))
}

fn give_stack(game: &mut Game, target: ConnectionId, prototype: &ItemStack, size: i32) {
    let mut copy = prototype.copy_with_count(size);
    let Some(player) = game.player_mut(target) else {
        return;
    };
    let added = player.add_item(&mut copy);
    if !added || copy.count > 0 {
        game.drop_from_player(target, copy, Dropped::Owned);
        return;
    }
    game.drop_from_player(
        target,
        prototype.copy_with_count(prototype.count),
        Dropped::Fake,
    );
    play_pickup_sound(game, target);
    broadcast_inventory(game, target);
}

pub fn play_pickup_sound(game: &mut Game, target: ConnectionId) {
    let Some(player) = game.player_mut(target) else {
        return;
    };
    let random = player.random();
    let pitch = ((random.next_float() - random.next_float()) * 0.7 + 1.0) * 2.0;
    let (level, position) = (player.level_index(), player.position());
    game.play_sound(level, &PICKUP, position, PICKUP_VOLUME, pitch);
}
