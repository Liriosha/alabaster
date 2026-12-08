use calcite_ai::brain::BrainView;
use calcite_ai::brain::behaviors::{ShoreView, WATER};
use calcite_ai::brain::keys::PLAY_DEAD_TICKS;
use calcite_ai::brain::mobs::axolotl::{AxolotlView, update_activity};
use calcite_data::effect_ids::REGENERATION;

use super::axolotl::playing_dead_value;
use super::hurt::{dead_or_dying, in_entity_tag};
use super::view::MobCtx;
use crate::game::entities::tick::Effect;
use crate::game::play::EffectInstance;
use crate::physics::Aabb;

const PLAY_DEAD_REGENERATION: i32 = 200;

impl AxolotlView for MobCtx<'_> {
    fn living_in_water(&self, id: i32) -> bool {
        self.store.get(id).is_some_and(|entity| entity.in_water())
    }

    fn kind_in_tag(&self, kind: u32, tag: &str) -> bool {
        in_entity_tag(kind as usize, tag)
    }

    fn water_at(&self, block: [i32; 3]) -> bool {
        self.fluid_in_tag(block, WATER)
    }

    fn regenerate(&mut self) {
        let regeneration =
            EffectInstance::new(REGENERATION, PLAY_DEAD_REGENERATION, 0, false, true);
        self.effects
            .push(Effect::Afflict(self.id, Box::new(regeneration)));
    }

    fn slaying_player(&self, target: i32) -> Option<i32> {
        let entity = self.store.get(target)?;
        let mob = super::state(entity)?;
        if !dead_or_dying(entity) {
            return None;
        }
        let game_time = BrainView::game_time(self);
        let (_, attacker) = mob.combat.recent_hurt(game_time)?;
        attacker.filter(|&id| self.players.iter().any(|player| player.glimpse.id == id))
    }

    fn player_within(&self, player: i32, inflate: f64) -> bool {
        let Some(glimpse) = self
            .players
            .iter()
            .find(|candidate| candidate.glimpse.id == player)
        else {
            return false;
        };
        let area = self.nearby_box([inflate; 3]);
        let [x, y, z] = glimpse.glimpse.position;
        let half = f64::from(glimpse.glimpse.size[0]) / 2.0;
        let body = Aabb {
            min: [x - half, y, z - half],
            max: [x + half, y + f64::from(glimpse.glimpse.size[1]), z + half],
        };
        area.intersects(&body)
    }

    fn apply_supporting_effects(&mut self, player: i32) {
        self.effects.push(Effect::Support(player));
    }
}

pub fn after_brain(ctx: &mut MobCtx<'_>) {
    update_activity(ctx);
    let playing = ctx
        .memories()
        .get_copy(PLAY_DEAD_TICKS)
        .is_some_and(|ticks| ticks > 0);
    ctx.synched.push(playing_dead_value(playing));
    ctx.controls.held = playing;
}
