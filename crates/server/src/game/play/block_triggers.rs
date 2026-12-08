use super::PlayListener;
use super::advancements::{Hooked, Interaction, PlayerAdvancements, Rewards};
use super::combat::Arena;
use super::sight::Signal;

impl PlayListener {
    pub fn trigger_construct_beacon(&mut self, levels: i32, arena: &mut Arena) {
        self.trigger(arena, |advancements, rewards| {
            advancements.construct_beacon(levels, rewards)
        });
    }

    pub fn trigger_crafter_recipe_crafted(
        &mut self,
        recipe: u16,
        ingredients: &[calcite_items::ItemStack],
        arena: &mut Arena,
    ) {
        self.trigger(arena, |advancements, rewards| {
            advancements.crafter_recipe_crafted(recipe, ingredients, rewards)
        });
    }

    pub fn trigger_avoid_vibration(&mut self, arena: &mut Arena) {
        self.trigger(arena, PlayerAdvancements::avoid_vibration);
    }

    pub fn trigger_hero_of_the_village(&mut self, arena: &mut Arena) {
        self.trigger(arena, PlayerAdvancements::hero_of_the_village);
    }

    pub fn trigger_voluntary_exile(&mut self, arena: &mut Arena) {
        self.trigger(arena, PlayerAdvancements::voluntary_exile);
    }

    pub fn trigger_started_riding(&mut self, arena: &mut Arena) {
        self.trigger(arena, PlayerAdvancements::started_riding);
    }

    pub fn trigger_slept_in_bed(&mut self, arena: &mut Arena) {
        self.trigger(arena, PlayerAdvancements::slept_in_bed);
    }

    pub fn trigger_interacted_with_entity(
        &mut self,
        used: &calcite_items::ItemStack,
        entity: calcite_loot::EntityFacts,
        arena: &mut Arena,
    ) {
        let level = &arena.shared.world.levels[self.level];
        let interaction = Interaction {
            entity,
            origin: self.movement.body.position,
            level,
        };
        let random = &level.sound_seeds;
        self.trigger(arena, |advancements, rewards| {
            advancements.interacted_with_entity(used, &interaction, random, rewards)
        });
    }

    pub fn trigger_thrown_item_picked_up_by_entity(
        &mut self,
        picked: &calcite_items::ItemStack,
        entity: calcite_loot::EntityFacts,
        arena: &mut Arena,
    ) {
        let level = &arena.shared.world.levels[self.level];
        let collector = Interaction {
            entity,
            origin: self.movement.body.position,
            level,
        };
        let random = &level.sound_seeds;
        self.trigger(arena, |advancements, rewards| {
            advancements.thrown_item_picked_up_by_entity(picked, &collector, random, rewards)
        });
    }

    pub fn trigger_thrown_item_picked_up(
        &mut self,
        stack: &calcite_items::ItemStack,
        thrower: &calcite_loot::EntityFacts,
        arena: &mut Arena,
    ) {
        let level = &arena.shared.world.levels[self.level];
        let origin = self.movement.body.position;
        let random = &level.sound_seeds;
        self.trigger(arena, |advancements, rewards| {
            advancements.thrown_item_picked_up_by_player(
                stack,
                thrower,
                (origin, level),
                random,
                rewards,
            )
        });
    }

    pub fn trigger_enter_block(&mut self, state: calcite_data::BlockState, arena: &mut Arena) {
        self.trigger(arena, |advancements, rewards| {
            advancements.enter_block(state, rewards)
        });
    }

    pub fn trigger_sheared_equipment(
        &mut self,
        stack: &calcite_items::ItemStack,
        wearer: &calcite_loot::EntityFacts,
        arena: &mut Arena,
    ) {
        let level = &arena.shared.world.levels[self.level];
        let origin = self.movement.body.position;
        let random = &level.sound_seeds;
        self.trigger(arena, |advancements, rewards| {
            advancements.sheared_equipment(stack, wearer, (origin, level), random, rewards)
        });
    }

    pub fn trigger_killed_by_arrow(
        &mut self,
        victims: &[calcite_loot::EntityFacts],
        weapon: Option<&calcite_items::ItemStack>,
        arena: &mut Arena,
    ) {
        let level = &arena.shared.world.levels[self.level];
        let origin = self.movement.body.position;
        let random = &level.sound_seeds;
        self.trigger(arena, |advancements, rewards| {
            advancements.killed_by_arrow(victims, weapon, (origin, level), random, rewards)
        });
    }

    pub fn trigger_fishing_rod_hooked(&mut self, hooked: &Hooked, arena: &mut Arena) {
        self.trigger(arena, |advancements, rewards| {
            advancements.fishing_rod_hooked(hooked, rewards)
        });
    }

    pub fn trigger_bee_nest_destroyed(
        &mut self,
        state: calcite_data::BlockState,
        tool: &calcite_items::ItemStack,
        bees: i32,
        arena: &mut Arena,
    ) {
        self.trigger(arena, |advancements, rewards| {
            advancements.bee_nest_destroyed(state, tool, bees, rewards)
        });
    }

    pub fn trigger_villager_trade(
        &mut self,
        bought: &calcite_items::ItemStack,
        villager: calcite_loot::EntityFacts,
        arena: &mut Arena,
    ) {
        let level = &arena.shared.world.levels[self.level];
        let traded = Interaction {
            entity: villager,
            origin: self.movement.body.position,
            level,
        };
        let random = &level.sound_seeds;
        self.trigger(arena, |advancements, rewards| {
            advancements.villager_trade(bought, &traded, random, rewards)
        });
    }

    pub fn trigger_cured_zombie_villager(
        &mut self,
        zombie: calcite_loot::EntityFacts,
        villager: &calcite_loot::EntityFacts,
        arena: &mut Arena,
    ) {
        let level = &arena.shared.world.levels[self.level];
        let cured = Interaction {
            entity: zombie,
            origin: self.movement.body.position,
            level,
        };
        let random = &level.sound_seeds;
        self.trigger(arena, |advancements, rewards| {
            advancements.cured_zombie_villager(&cured, villager, random, rewards)
        });
    }

    pub fn trigger_summoned_entity(
        &mut self,
        entity: calcite_loot::EntityFacts,
        arena: &mut Arena,
    ) {
        let level = &arena.shared.world.levels[self.level];
        let summoned = Interaction {
            entity,
            origin: self.movement.body.position,
            level,
        };
        let random = &level.sound_seeds;
        self.trigger(arena, |advancements, rewards| {
            advancements.summoned_entity(&summoned, random, rewards)
        });
    }

    pub fn trigger_tame_animal(&mut self, entity: calcite_loot::EntityFacts, arena: &mut Arena) {
        let level = &arena.shared.world.levels[self.level];
        let tamed = Interaction {
            entity,
            origin: self.movement.body.position,
            level,
        };
        let random = &level.sound_seeds;
        self.trigger(arena, |advancements, rewards| {
            advancements.tame_animal(&tamed, random, rewards)
        });
    }

    pub(super) fn trigger(
        &mut self,
        arena: &mut Arena,
        fire: impl FnOnce(&mut PlayerAdvancements, &mut Rewards),
    ) {
        let mut announcements = Vec::new();
        let (advancements, mut rewards) = self.rewards(
            arena.commands,
            arena.shared,
            arena.scores.board,
            &mut announcements,
        );
        fire(advancements, &mut rewards);
        for broadcast in announcements {
            self.signal(Signal::Announce(broadcast));
        }
    }
}
