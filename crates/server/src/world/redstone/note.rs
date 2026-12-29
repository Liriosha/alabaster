use calcite_data::{BlockState, Direction, instrument_named, note_pitch};
use calcite_random::RandomSource;

use super::super::Level;
use super::super::block_entities::Data;
use super::super::block_events::{EventSound, SoundName};
use super::super::blocks::Pos;
use super::super::game_events::{Context, Source};
use super::{POWERED, is_true, number, value, with_number, with_powered};

const INSTRUMENT: &str = "instrument";
const NOTE: &str = "note";
const NOTE_VOLUME: f32 = 3.0;
const NOTES: i32 = 25;
const NOTE_BLOCK_PLAY: &str = "minecraft:note_block_play";
const UNTUNED_PITCH: f32 = 1.0;

impl Level {
    pub(super) fn note_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        let signal = self.has_neighbor_signal(pos);
        if signal == is_true(state, POWERED) {
            return;
        }
        if signal {
            self.play_note(state, pos, None);
        }
        self.set_block_and_update(pos, with_powered(state, signal));
    }

    pub fn tune_note(&mut self, state: BlockState, pos: Pos, source: Option<Source>) {
        let tuned = with_number(state, NOTE, (number(state, NOTE) + 1) % NOTES);
        self.set_block_and_update(pos, tuned);
        self.play_note(tuned, pos, source);
    }

    pub fn play_note(&mut self, state: BlockState, pos: Pos, source: Option<Source>) {
        let Some(instrument) = value(state, INSTRUMENT).and_then(instrument_named) else {
            return;
        };
        if instrument.works_above_note_block || self.block(Direction::Up.relative(pos)).is_air() {
            self.block_event(pos, state.block(), 0, 0);
            self.block_game_event(NOTE_BLOCK_PLAY, pos, Context::of(source, None));
        }
    }

    fn head_note_sound(&self, pos: Pos) -> Option<String> {
        match &self.block_entity(pos)?.data {
            Data::Skull(skull) => skull.note_block_sound.clone(),
            _ => None,
        }
    }

    pub(in crate::world) fn note_triggered(
        &mut self,
        state: BlockState,
        pos: Pos,
    ) -> Option<EventSound> {
        let instrument = value(state, INSTRUMENT).and_then(instrument_named)?;
        let pitch = if instrument.tunable {
            note_pitch(number(state, NOTE) as usize).unwrap_or(UNTUNED_PITCH)
        } else {
            UNTUNED_PITCH
        };
        let event = if instrument.custom_sound {
            SoundName::Direct(self.head_note_sound(Direction::Up.relative(pos))?)
        } else {
            SoundName::Registered(u32::try_from(instrument.sound).ok()?)
        };
        let seed = self.random.next_long();
        Some(EventSound {
            event,
            volume: NOTE_VOLUME,
            pitch,
            seed,
        })
    }
}
