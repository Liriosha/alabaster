use calcite_random::RandomSource;

use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::mob::{MobView, PlayerGlimpse};
use crate::selector::{Goal, adjusted_tick_delay};
use crate::targeting::{Targeting, origin};

const LOOK_MIN: i32 = 40;
const LOOK_SPREAD: i32 = 40;
const LOOK_SPEED: f32 = 10.0;

pub trait BeggarView: MobView {
    fn interesting(&self, item: u32) -> bool;

    fn set_interested(&mut self, interested: bool);
}

pub struct BegGoal {
    player: Option<PlayerGlimpse>,
    look_distance: f32,
    look_time: i32,
}

impl BegGoal {
    pub fn new(look_distance: f32) -> BegGoal {
        BegGoal {
            player: None,
            look_distance,
            look_time: 0,
        }
    }

    fn current<C: BeggarView>(&self, mob: &C) -> Option<PlayerGlimpse> {
        let player = self.player?;
        mob.players()
            .iter()
            .find(|seen| seen.glimpse.id == player.glimpse.id)
            .copied()
    }

    fn holding_interesting<C: BeggarView>(mob: &C, player: &PlayerGlimpse) -> bool {
        player.hands.iter().any(|&item| mob.interesting(item))
    }
}

impl<C: BeggarView> Goal<C> for BegGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let targeting = Targeting::non_combat().range(f64::from(self.look_distance));
        let at = origin(mob);
        self.player = targeting.nearest_player(mob, at, |_| true);
        self.player
            .is_some_and(|player| Self::holding_interesting(mob, &player))
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        let Some(player) = self.current(mob) else {
            return false;
        };
        if !player.glimpse.alive {
            return false;
        }
        if mob.distance_to_sqr(player.glimpse.position)
            > f64::from(self.look_distance * self.look_distance)
        {
            return false;
        }
        self.look_time > 0 && Self::holding_interesting(mob, &player)
    }

    fn start(&mut self, mob: &mut C) {
        mob.set_interested(true);
        let ticks = LOOK_MIN + mob.random().next_int_bounded(LOOK_SPREAD);
        self.look_time = adjusted_tick_delay(false, ticks);
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_interested(false);
        self.player = None;
    }

    fn tick(&mut self, mob: &mut C) {
        if let Some(player) = self.current(mob) {
            let angle = mob.body().max_head_x_rot() as f32;
            let [x, _, z] = player.glimpse.position;
            mob.controls()
                .look
                .set_look_at_with([x, player.glimpse.eye_y, z], LOOK_SPEED, angle);
        }
        self.look_time -= 1;
    }
}
