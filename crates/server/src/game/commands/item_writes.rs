use calcite_items::ItemStack;
use calcite_loot::slot_writes::SlotHost;
use calcite_loot::{EntityParams, EntityTarget, Escaped, SlotHolder, empty_slot};

use super::super::entities::SlotWritten;
use super::super::play::SlotWrite;
use super::super::{Game, Listener};
use super::Target;
use super::arguments::LootArgument;
use crate::messages::ConnectionId;
use crate::world::Level;
use crate::world::blocks::Pos;
use crate::world::drops::LootSite;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Writable {
    Player(ConnectionId),
    Block(Pos),
    Entity(usize, i32),
}

impl Writable {
    pub fn of(target: Target) -> Writable {
        match target {
            Target::Player(id) => Writable::Player(id),
            Target::Entity(level, id) => Writable::Entity(level, id),
        }
    }
}

pub struct CommandSlots<'g, 'm> {
    pub game: &'g mut Game,
    pub level: usize,
    pub container: Writable,
    pub this: Option<Target>,
    pub modifier: Option<(&'m LootArgument, &'m LootSite)>,
    pub thrown: Option<Escaped>,
}

impl CommandSlots<'_, '_> {
    fn live(&self, holder: SlotHolder) -> Option<Writable> {
        match holder {
            SlotHolder::Container => Some(self.container),
            SlotHolder::Entity(EntityTarget::This) => self.this.map(Writable::of),
            _ => None,
        }
    }

    fn container_len(&self, pos: Pos) -> usize {
        self.game.shared.world.levels[self.level]
            .command_container_items(pos)
            .map_or(0, <[Option<ItemStack>]>::len)
    }

    fn with_player<T>(
        &mut self,
        id: ConnectionId,
        write: impl FnOnce(
            &mut super::super::play::PlayListener,
            &crate::outbox::Outbox,
            &crate::game::Shared,
        ) -> T,
    ) -> Option<T> {
        let peer = self.game.peers.get_mut(&id)?;
        let Listener::Play(player) = &mut peer.listener else {
            return None;
        };
        Some(write(player, &peer.commands, &self.game.shared))
    }

    fn entity_write(&mut self, level: usize, id: i32, slot: i32, stack: ItemStack) -> bool {
        matches!(
            self.game.set_entity_slot(level, id, slot, stack),
            SlotWritten::Written(_)
        )
    }

    fn block_slot(&mut self, pos: Pos, slot: i32) -> ItemStack {
        let level = &mut self.game.shared.world.levels[self.level];
        level.unpack_loot(pos, None);
        level
            .command_container_items(pos)
            .and_then(|items| items.get(slot as usize))
            .cloned()
            .flatten()
            .unwrap_or_else(empty_slot)
    }
}

impl SlotHost for CommandSlots<'_, '_> {
    fn has_slot(&self, holder: SlotHolder, slot: i32) -> bool {
        match self.live(holder) {
            Some(Writable::Player(id)) => self
                .game
                .player(id)
                .is_some_and(|player| player.slot_item(slot).is_some()),
            Some(Writable::Block(pos)) => {
                usize::try_from(slot).is_ok_and(|slot| slot < self.container_len(pos))
            }
            Some(Writable::Entity(level, id)) => self
                .game
                .target_slots(Target::Entity(level, id))
                .get(slot)
                .is_some(),
            None => false,
        }
    }

    fn slot(&mut self, holder: SlotHolder, slot: i32) -> ItemStack {
        match self.live(holder) {
            Some(Writable::Player(id)) => self
                .game
                .player(id)
                .and_then(|player| player.slot_item(slot).flatten().cloned())
                .unwrap_or_else(empty_slot),
            Some(Writable::Block(pos)) => self.block_slot(pos, slot),
            Some(Writable::Entity(level, id)) => {
                self.game.unpack_chest_vehicle(level, id);
                self.game
                    .target_slots(Target::Entity(level, id))
                    .get(slot)
                    .cloned()
                    .unwrap_or_else(empty_slot)
            }
            None => empty_slot(),
        }
    }

    fn set_slot(&mut self, holder: SlotHolder, slot: i32, stack: ItemStack) -> bool {
        match self.live(holder) {
            Some(Writable::Player(id)) => {
                let written = self.with_player(id, |player, commands, shared| {
                    player.set_slot_item(slot, Some(stack), commands, shared)
                });
                match written {
                    Some(SlotWrite::Written(sound)) => {
                        if let Some(sound) = sound {
                            self.game.send_sound(&sound, None);
                        }
                        true
                    }
                    Some(SlotWrite::Rejected) | None => false,
                }
            }
            Some(Writable::Block(pos)) => {
                let level = &mut self.game.shared.world.levels[self.level];
                level.unpack_loot(pos, None);
                level.set_command_item(pos, slot as usize, stack);
                true
            }
            Some(Writable::Entity(level, id)) => self.entity_write(level, id, slot, stack),
            None => false,
        }
    }

    fn update_slot(&mut self, holder: SlotHolder, slot: i32, stack: ItemStack) {
        match self.live(holder) {
            Some(Writable::Player(id)) => {
                self.with_player(id, |player, _, _| {
                    player.replace_slot_item(slot, Some(stack))
                });
            }
            Some(Writable::Block(pos)) => {
                if let Some(item) = self.game.shared.world.levels[self.level]
                    .container_items_mut(pos)
                    .and_then(|items| items.get_mut(slot as usize))
                {
                    *item = (!stack.is_empty()).then_some(stack);
                }
            }
            Some(Writable::Entity(level, id)) => {
                self.entity_write(level, id, slot, stack);
            }
            None => {}
        }
    }

    fn modified(&mut self, stack: ItemStack) -> ItemStack {
        let Some((argument, site)) = &self.modifier else {
            return stack;
        };
        match modified(
            &mut self.game.shared.world.levels[self.level],
            argument,
            site,
            stack.clone(),
        ) {
            Ok(changed) => changed,
            Err(escaped) => {
                self.thrown.get_or_insert(escaped);
                stack
            }
        }
    }

    fn throw(&mut self, exception: &str) {
        self.thrown
            .get_or_insert_with(|| Escaped(exception.to_owned()));
    }
}

pub fn modified(
    level: &mut Level,
    argument: &LootArgument,
    site: &LootSite,
    stack: ItemStack,
) -> Result<ItemStack, Escaped> {
    let mut changed = level.compute(site, |params, random| {
        calcite_loot::modified_item(argument.modifier(), stack, params, random)
    })?;
    changed.count = changed.count.min(changed.max_stack_size());
    Ok(changed)
}

pub fn modifier_site(
    game: &Game,
    origin: [f64; 3],
    this: Option<Target>,
    argument: &LootArgument,
) -> LootSite {
    let facts = this.and_then(|target| game.loot_facts(target));
    let present = facts.is_some();
    let mut entity = EntityParams {
        this_absent: !present,
        this: facts.unwrap_or_default(),
        ..EntityParams::default()
    };
    game.resolve_loot_texts(&mut entity);
    game.resolve_texts_from(&mut entity, argument.inline_texts());
    LootSite {
        origin,
        entity: present.then_some(entity),
        block: None,
    }
}
