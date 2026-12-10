use calcite_ai::AnimalView;

use super::super::view::MobCtx;
use super::super::voice::{Voicing, base_pitch, sound_effect, sound_id};
use super::polar_bear::{WARNING_SOUND, WARNING_TICKS, standing_value};
use crate::game::sounds::NEUTRAL;

impl MobCtx<'_> {
    pub fn stand_bear(&mut self, standing: bool) {
        if self.bear_warning.is_some() {
            self.synched.push(standing_value(standing));
        }
    }

    pub fn warn_bear(&mut self) {
        let baby = self.age() < 0;
        let position = self.me.body.position;
        let Some(ticks) = self.bear_warning.as_deref_mut() else {
            return;
        };
        if *ticks > 0 {
            return;
        }
        *ticks = WARNING_TICKS;
        let voicing = Voicing {
            volume: 1.0,
            baby,
            pitch: base_pitch(baby),
            source: NEUTRAL,
            pitch_scale: 1.0,
        };
        self.effects.extend(sound_effect(
            self.data,
            self.random,
            position,
            sound_id(WARNING_SOUND),
            &voicing,
        ));
    }
}
