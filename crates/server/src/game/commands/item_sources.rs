use calcite_items::ItemStack;
use calcite_loot::{EntityFacts, EntityParams, SlotSource};

use super::arguments::{SlotArgument, entity};
use super::item::{SOURCE, SOURCE_NOT_A_CONTAINER, container_pos};
use super::message::{CommandError, failure, string as string_tag};
use super::{Ctx, Target};
use crate::game::Game;
use crate::world::Level;
use crate::world::slot_reads::SlotRead;

const NO_SUCH_SLOT: &str = "commands.item.source.no_such_slot";
const NO_SUCH_UNNAMED_SLOT: &str = "commands.item.source.no_such_slot.unnamed";

fn this_params(game: &Game, context: &Ctx) -> EntityParams {
    let this = context
        .source
        .entity
        .map(|source| game.target_slots(source));
    EntityParams {
        this_absent: this.is_none(),
        this: EntityFacts {
            slots: this.unwrap_or_default(),
            ..EntityFacts::default()
        },
        ..EntityParams::default()
    }
}

type Reader<T> = fn(&Level, &SlotRead<'_>) -> T;

fn block_read<T>(
    game: &mut Game,
    context: &Ctx,
    source: &SlotSource,
    this: &EntityParams,
    counting: bool,
    run: Reader<T>,
) -> Result<Vec<T>, CommandError> {
    let pos = container_pos(game, context, SOURCE, SOURCE_NOT_A_CONTAINER)?;
    let origin = context.source.position;
    let level = &mut game.shared.world.levels[context.source.level];
    let container = level.container_slots(pos);
    if level.reads_slot_container(
        &SlotRead {
            source,
            origin,
            this,
            container: &container,
        },
        counting,
    ) {
        level.unpack_loot(pos, None);
    }
    let container = level.container_slots(pos);
    Ok(vec![run(
        level,
        &SlotRead {
            source,
            origin,
            this,
            container: &container,
        },
    )])
}

fn entity_read<T>(
    game: &mut Game,
    context: &Ctx,
    source: &SlotSource,
    this: &EntityParams,
    counting: bool,
    run: Reader<T>,
) -> Result<Vec<T>, CommandError> {
    let origin = context.source.position;
    let mut found = Vec::new();
    for target in game.get_entities(entity(context, SOURCE), &context.source)? {
        let mut container = game.target_slots(target);
        let level = &game.shared.world.levels[context.source.level];
        let reads = level.reads_slot_container(
            &SlotRead {
                source,
                origin,
                this,
                container: &container,
            },
            counting,
        );
        if let (true, Target::Entity(at, id)) = (reads, target)
            && game.unpack_chest_vehicle(at, id)
        {
            container = game.target_slots(target);
        }
        let level = &game.shared.world.levels[context.source.level];
        found.push(run(
            level,
            &SlotRead {
                source,
                origin,
                this,
                container: &container,
            },
        ));
    }
    Ok(found)
}

fn read_slots<T>(
    game: &mut Game,
    context: &Ctx,
    block: bool,
    slots: &SlotArgument,
    counting: bool,
    run: Reader<T>,
) -> Result<Vec<T>, CommandError> {
    let this = this_params(game, context);
    slots.with_source(|source| match block {
        true => block_read(game, context, source, &this, counting, run),
        false => entity_read(game, context, source, &this, counting, run),
    })
}

pub(super) fn source_slot_items(
    game: &mut Game,
    context: &Ctx,
    block: bool,
    slots: &SlotArgument,
) -> Result<Vec<Option<ItemStack>>, CommandError> {
    let copies = read_slots(game, context, block, slots, false, Level::slot_copies)?;
    Ok(copies
        .into_iter()
        .flatten()
        .map(|stack| (!stack.is_empty()).then_some(stack))
        .collect())
}

pub(super) fn source_slot_count(
    game: &mut Game,
    context: &Ctx,
    block: bool,
    slots: &SlotArgument,
) -> Result<usize, CommandError> {
    Ok(
        read_slots(game, context, block, slots, true, Level::slot_count)?
            .into_iter()
            .sum(),
    )
}

pub(super) fn no_such_source_slot(slots: &SlotArgument) -> CommandError {
    match slots.name() {
        Some(name) => failure(NO_SUCH_SLOT, vec![string_tag(name)]),
        None => failure(NO_SUCH_UNNAMED_SLOT, Vec::new()),
    }
}
