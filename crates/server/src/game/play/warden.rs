use calcite_world::SavedWardenTracker;

use super::effects::EffectInstance;
use super::{ADVENTURE, PlayListener, SURVIVAL};

impl PlayListener {
    pub(in crate::game) fn warden_tracker(&self) -> SavedWardenTracker {
        self.timers.warden
    }

    pub(in crate::game) fn set_warden_tracker(&mut self, tracker: SavedWardenTracker) {
        self.timers.warden = tracker;
    }

    pub(in crate::game) fn takes_darkness(
        &self,
        center: [f64; 3],
        radius: f64,
        darkness: &EffectInstance,
        limit: i32,
    ) -> bool {
        let position = self.position();
        let close = (0..3)
            .map(|axis| (position[axis] - center[axis]).powi(2))
            .sum::<f64>()
            < radius * radius;
        let survival = self.game_mode == SURVIVAL || self.game_mode == ADVENTURE;
        let weaker = self.effects.get(darkness.effect).is_none_or(|active| {
            active.amplifier < darkness.amplifier
                || !active.is_infinite() && active.duration < limit
        });
        survival && close && weaker
    }
}
