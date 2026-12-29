use calcite_random::RandomSource;

use super::target::Tracking;
use crate::combat::{CombatTargeting, CombatView, Combatant};
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::mob::{body_box, boxes_intersect};
use crate::selector::{Goal, adjusted_tick_delay};
use crate::targeting::Targeting;

const OFFER_CHANCE: i32 = 8000;
const OFFER_TICKS: i32 = 400;
const OFFER_RANGE: f64 = 6.0;
const OFFER_INFLATE: [f64; 3] = [6.0, 2.0, 6.0];
const OFFER_LOOK: f32 = 30.0;
const DEFEND_RANGE: f64 = 64.0;
const DEFEND_INFLATE: [f64; 3] = [10.0, 8.0, 10.0];
const HATED: i32 = -100;

pub trait GolemView: CombatView {
    fn gift_candidates(&self, area: [[f64; 3]; 2]) -> Vec<Combatant>;

    fn offer_flower(&mut self, offer: bool);

    fn accepts_gift(&self, id: i32) -> bool;

    fn give_flower(&mut self, id: i32);

    fn villagers_in(&self, area: [[f64; 3]; 2]) -> Vec<Combatant>;

    fn reputation(&self, villager: i32, player: i32) -> i32;
}

fn inflated<C: GolemView>(mob: &C, [x, y, z]: [f64; 3]) -> [[f64; 3]; 2] {
    let body = mob.body();
    let [low, high] = body_box(body.position(), [body.width(), body.height()]);
    [
        [low[0] - x, low[1] - y, low[2] - z],
        [high[0] + x, high[1] + y, high[2] + z],
    ]
}

#[derive(Default)]
pub struct OfferFlowerGoal {
    entity: Option<Combatant>,
    tick: i32,
}

impl OfferFlowerGoal {
    fn nearest_candidate<C: GolemView>(mob: &mut C) -> Option<Combatant> {
        let conditions = Targeting::non_combat().range(OFFER_RANGE);
        let origin = mob.body().position();
        let mut best: Option<(f64, Combatant)> = None;
        for candidate in mob.gift_candidates(inflated(mob, OFFER_INFLATE)) {
            if !conditions.test(
                mob,
                &candidate.glimpse,
                candidate.seen_by_anyone,
                candidate.visibility,
            ) {
                continue;
            }
            let distance = candidate.glimpse.distance_to_sqr(origin);
            if best.is_none_or(|(nearest, _)| distance < nearest) {
                best = Some((distance, candidate));
            }
        }
        best.map(|(_, candidate)| candidate)
    }
}

impl<C: GolemView> Goal<C> for OfferFlowerGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if !mob.bright_outside() || mob.random().next_int_bounded(OFFER_CHANCE) != 0 {
            return false;
        }
        self.entity = OfferFlowerGoal::nearest_candidate(mob);
        self.entity.is_some()
    }

    fn can_continue_to_use(&mut self, _mob: &mut C) -> bool {
        self.tick > 0
    }

    fn start(&mut self, mob: &mut C) {
        self.tick = adjusted_tick_delay(Goal::<C>::requires_update_every_tick(self), OFFER_TICKS);
        mob.offer_flower(true);
    }

    fn stop(&mut self, mob: &mut C) {
        mob.offer_flower(false);
        if let Some(entity) = self.entity.take()
            && self.tick == 0
            && mob.accepts_gift(entity.glimpse.id)
            && let Some(glimpse) = mob.glimpse(entity.glimpse.id)
            && boxes_intersect(
                inflated(mob, OFFER_INFLATE),
                body_box(glimpse.position, glimpse.size),
            )
        {
            mob.give_flower(entity.glimpse.id);
        }
    }

    fn tick(&mut self, mob: &mut C) {
        if let Some(entity) = &self.entity {
            let glimpse = mob.glimpse(entity.glimpse.id).unwrap_or(entity.glimpse);
            mob.controls().look.set_look_at_with(
                [glimpse.position[0], glimpse.eye_y, glimpse.position[2]],
                OFFER_LOOK,
                OFFER_LOOK,
            );
        }
        self.tick -= 1;
    }
}

pub struct DefendVillageTargetGoal {
    tracking: Tracking,
    potential: Option<i32>,
}

impl Default for DefendVillageTargetGoal {
    fn default() -> DefendVillageTargetGoal {
        DefendVillageTargetGoal {
            tracking: Tracking::new(false),
            potential: None,
        }
    }
}

impl<C: GolemView> Goal<C> for DefendVillageTargetGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Target])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let area = inflated(mob, DEFEND_INFLATE);
        let conditions = CombatTargeting::new().range(DEFEND_RANGE);
        let villagers: Vec<Combatant> = mob
            .villagers_in(area)
            .into_iter()
            .filter(|villager| conditions.test(mob, villager, |_| true))
            .collect();
        let [low, high] = area;
        let players: Vec<Combatant> = mob
            .players()
            .iter()
            .filter(|player| {
                (0..3).all(|axis| {
                    player.glimpse.position[axis] >= low[axis]
                        && player.glimpse.position[axis] < high[axis]
                })
            })
            .map(Combatant::of_player)
            .collect();
        let players: Vec<Combatant> = players
            .into_iter()
            .filter(|player| conditions.test(mob, player, |_| true))
            .collect();
        for villager in &villagers {
            for player in &players {
                if mob.reputation(villager.glimpse.id, player.glimpse.id) <= HATED {
                    self.potential = Some(player.glimpse.id);
                }
            }
        }
        let Some(potential) = self.potential else {
            return false;
        };
        mob.combatant(potential)
            .is_none_or(|target| !(target.player && target.creative_or_spectator))
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.tracking.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        mob.set_target(self.potential);
        self.tracking.start();
    }

    fn stop(&mut self, mob: &mut C) {
        self.tracking.stop(mob);
    }
}
