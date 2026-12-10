use crate::combat::CombatView;
use crate::controls::Controlled;
use crate::flags::Flags;
use crate::selector::Goal;

const ALERT_RANGE_Y: f64 = 10.0;

pub trait NeutralView: CombatView {
    fn forget_current_target_and_refresh_anger(&mut self);

    fn refresh_anger_of_kin(&mut self, area: [f64; 6]);
}

pub struct ResetUniversalAngerTargetGoal {
    alert_others_of_same_type: bool,
    last_hurt_by_player_timestamp: i32,
}

impl ResetUniversalAngerTargetGoal {
    pub fn new(alert_others_of_same_type: bool) -> ResetUniversalAngerTargetGoal {
        ResetUniversalAngerTargetGoal {
            alert_others_of_same_type,
            last_hurt_by_player_timestamp: 0,
        }
    }

    fn hurt_by_player_at<C: NeutralView>(mob: &C) -> Option<i32> {
        let (id, timestamp) = mob.last_hurt_by_mob()?;
        mob.combatant(id)
            .filter(|attacker| attacker.player)
            .map(|_| timestamp)
    }
}

impl<C: NeutralView> Goal<C> for ResetUniversalAngerTargetGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.universal_anger()
            && Self::hurt_by_player_at(mob)
                .is_some_and(|timestamp| timestamp > self.last_hurt_by_player_timestamp)
    }

    fn start(&mut self, mob: &mut C) {
        self.last_hurt_by_player_timestamp =
            mob.last_hurt_by_mob().map_or(0, |(_, timestamp)| timestamp);
        mob.forget_current_target_and_refresh_anger();
        if self.alert_others_of_same_type {
            let within = mob.follow_range();
            let [x, y, z] = mob.body().position();
            let area = [
                x - within,
                y - ALERT_RANGE_Y,
                z - within,
                x + 1.0 + within,
                y + 1.0 + ALERT_RANGE_Y,
                z + 1.0 + within,
            ];
            mob.refresh_anger_of_kin(area);
        }
    }
}
