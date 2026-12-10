use super::PlayListener;
use super::item_use::UseContext;
use crate::world::projectile_hits::Struck;

const CUSTOM: &str = "minecraft:custom";
const BELL_RING: &str = "minecraft:bell_ring";
const TARGET_HIT: &str = "minecraft:target_hit";

impl PlayListener {
    pub(in crate::game) fn struck_by_own_projectile(
        &mut self,
        struck: &Struck,
        projectile: Option<&calcite_loot::EntityFacts>,
        context: &mut UseContext,
    ) {
        match *struck {
            Struck::Nothing => {}
            Struck::Rang => {
                self.award_named_stat(CUSTOM, BELL_RING, 1, context.commands, context.scores)
            }
            Struck::Target(signal) => {
                self.award_named_stat(CUSTOM, TARGET_HIT, 1, context.commands, context.scores);
                let (advancements, mut rewards) = self.rewards(
                    context.commands,
                    context.shared,
                    context.scores.board,
                    context.announcements,
                );
                advancements.target_hit(signal, projectile, &mut rewards);
            }
        }
    }
}
