use calcite_random::RandomSource;

use crate::brain::ByMob;
use crate::flags::Flags;
use crate::hands::{Hand, ItemHands};
use crate::selector::Goal;

const FINISH_VOLUME: f32 = 1.0;
const PITCH_SPREAD: f32 = 0.2;
const PITCH_BASE: f32 = 0.9;

pub trait ItemUserView<I, S>: ItemHands {
    fn hold_in_main_hand(&mut self, item: Option<&I>);

    fn play_sound(&mut self, sound: &S, volume: f32, pitch: f32);
}

pub struct UseItemGoal<I, S, P> {
    item: I,
    finish_using_sound: Option<S>,
    can_use_selector: P,
}

impl<I, S, P> UseItemGoal<I, S, P> {
    pub fn new(
        item: I,
        finish_using_sound: Option<S>,
        can_use_selector: P,
    ) -> UseItemGoal<I, S, P> {
        UseItemGoal {
            item,
            finish_using_sound,
            can_use_selector,
        }
    }
}

impl<C: ItemUserView<I, S>, I, S, P: ByMob<C, bool>> Goal<C> for UseItemGoal<I, S, P> {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.can_use_selector.of(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        mob.using_item()
    }

    fn start(&mut self, mob: &mut C) {
        mob.hold_in_main_hand(Some(&self.item));
        mob.start_using_item(Hand::Main);
    }

    fn stop(&mut self, mob: &mut C) {
        mob.hold_in_main_hand(None);
        if let Some(sound) = &self.finish_using_sound {
            let pitch = mob.random().next_float() * PITCH_SPREAD + PITCH_BASE;
            mob.play_sound(sound, FINISH_VOLUME, pitch);
        }
    }
}
