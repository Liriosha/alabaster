use crate::outbox::Outbox;
use calcite_protocol::play;

use super::PlayListener;
use super::advancements::Broadcast;
use crate::game::scoreboard::Scoreboard;
use crate::game::{Shared, send};

impl PlayListener {
    pub fn award_recipes(
        &mut self,
        commands: &Outbox,
        shared: &Shared,
        board: &Scoreboard,
        recipes: &[u16],
        announcements: &mut Vec<Broadcast>,
    ) -> i32 {
        let (advancements, mut rewards) = self.rewards(commands, shared, board, announcements);
        advancements.unlock_recipes(recipes, &mut rewards) as i32
    }

    pub fn trigger_recipe_crafted(
        &mut self,
        commands: &Outbox,
        shared: &Shared,
        board: &Scoreboard,
        (recipe, used): (&str, &[calcite_items::ItemStack]),
        announcements: &mut Vec<Broadcast>,
    ) {
        let (advancements, mut rewards) = self.rewards(commands, shared, board, announcements);
        advancements.recipe_crafted(recipe, used, &mut rewards);
    }

    pub fn learn_dropped_recipe(
        &mut self,
        commands: &Outbox,
        shared: &Shared,
        board: &Scoreboard,
        name: &std::sync::Arc<str>,
        announcements: &mut Vec<Broadcast>,
    ) {
        let (advancements, mut rewards) = self.rewards(commands, shared, board, announcements);
        advancements.unlock_dropped_recipe(name, &mut rewards);
    }

    pub fn reset_recipes(&mut self, commands: &Outbox, recipes: &[u16]) -> i32 {
        let data = calcite_data::recipes();
        let displays: Vec<u32> = recipes
            .iter()
            .filter_map(|&recipe| self.recipe_book.lock(&data, recipe))
            .flatten()
            .collect();
        if !displays.is_empty() {
            send(commands, play::recipe_book_remove(&displays));
        }
        displays.len() as i32
    }
}
