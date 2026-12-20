use crate::outbox::Outbox;
use calcite_items::{ItemStack, Patch};

use super::PlayListener;
use super::chatting::Followup;
use super::containers::Provider;
use super::menu::Acting;
use super::scores::Scores;
use crate::game::Shared;
use crate::game::sounds::sound_id;
use crate::game::text::Text;
use crate::world::Level;
use crate::world::block_entities::{BlockEntity, lock};
use crate::world::cooking::item_id;
use crate::world::interaction::NotPorted;

const CUSTOM: &str = "minecraft:custom";
const LOCKED: &str = "container.isLocked";
const LOCKED_SOUND: &str = "minecraft:block.chest.locked";
const AIR: &str = "minecraft:air";

impl PlayListener {
    pub(super) fn locked_out(&self, level: &Level, provider: &Provider) -> Result<bool, NotPorted> {
        let empty = ItemStack::new(item_id(AIR), 0, Patch::default());
        let held = self.main_hand().unwrap_or(&empty);
        for pos in &provider.locks {
            let key = level.block_entity(*pos).and_then(BlockEntity::lock);
            if !lock::unlocks(key, held).ok_or(NotPorted)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn refuse_locked(
        &mut self,
        provider: &Provider,
        commands: &Outbox,
        shared: &mut Shared,
        scores: &mut Scores,
        followups: &mut Vec<Followup>,
    ) {
        let mut acting = Acting::new(commands, false, shared, scores, self.level);
        self.refuse_menu(&mut acting);
        let message = Text::translatable(LOCKED, vec![provider.title.clone()]).into_tag();
        let _ = acting
            .commands
            .send(crate::game::SystemChat::new(&message, true).command(self.accepts_system_chat()));
        let level = &mut acting.shared.world.levels[self.level];
        level.play_sound_at(sound_id(LOCKED_SOUND), provider.center, 1.0, 1.0, false);
        let mut effects = Vec::new();
        level.drain_events(&mut effects);
        self.apply_effects(acting.commands, effects);
        if let Some(stat) = provider.stat {
            self.award_named_stat(CUSTOM, stat, 1, acting.commands, acting.scores);
        }
        acting.finish(followups);
    }
}
