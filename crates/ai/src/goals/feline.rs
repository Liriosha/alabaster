use calcite_random::RandomSource;

use super::avoid::{AvoidEntityGoal, AvoiderView};
use super::tempt::TemptGoal;
use crate::flags::Flags;
use crate::mob::Threats;
use crate::selector::{Goal, reduced_tick_delay};

const SELECT_ODDS: i32 = 600;
const DESELECT_ODDS: i32 = 500;

pub trait FelineView: AvoiderView {
    fn wary(&self) -> bool;

    fn set_tempting(&mut self, tempting: bool);
}

enum Shyness {
    Cat { selected: Option<i32> },
    Ocelot,
}

pub struct ShyTemptGoal {
    tempt: TemptGoal,
    shyness: Shyness,
}

impl ShyTemptGoal {
    pub fn cat(tempt: TemptGoal) -> ShyTemptGoal {
        ShyTemptGoal {
            tempt,
            shyness: Shyness::Cat { selected: None },
        }
    }

    pub fn ocelot(tempt: TemptGoal) -> ShyTemptGoal {
        ShyTemptGoal {
            tempt,
            shyness: Shyness::Ocelot,
        }
    }

    fn scares<C: FelineView>(&self, mob: &C) -> bool {
        match self.shyness {
            Shyness::Cat { selected } => {
                !(selected.is_some() && selected == self.tempt.player()) && self.tempt.can_scare()
            }
            Shyness::Ocelot => self.tempt.can_scare() && mob.wary(),
        }
    }
}

impl<C: FelineView> Goal<C> for ShyTemptGoal {
    fn debug_name(&self) -> &'static str {
        match self.shyness {
            Shyness::Cat { .. } => "CatTemptGoal",
            Shyness::Ocelot => "OcelotTemptGoal",
        }
    }

    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.tempt)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let tempted = Goal::<C>::can_use(&mut self.tempt, mob);
        match self.shyness {
            Shyness::Cat { .. } => tempted && mob.wary(),
            Shyness::Ocelot => tempted,
        }
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        let scares = self.scares(mob);
        self.tempt.continue_with(mob, scares)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.tempt, mob);
        mob.set_tempting(true);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.tempt, mob);
        mob.set_tempting(false);
    }

    fn held_entity(&self) -> Option<i32> {
        self.tempt.player()
    }

    fn tick(&mut self, mob: &mut C) {
        Goal::<C>::tick(&mut self.tempt, mob);
        let player = self.tempt.player();
        if let Shyness::Cat { selected } = &mut self.shyness {
            if selected.is_none()
                && mob
                    .random()
                    .next_int_bounded(reduced_tick_delay(SELECT_ODDS))
                    == 0
            {
                *selected = player;
            } else if mob
                .random()
                .next_int_bounded(reduced_tick_delay(DESELECT_ODDS))
                == 0
            {
                *selected = None;
            }
        }
    }
}

pub struct ShyAvoidGoal {
    avoid: AvoidEntityGoal,
    name: &'static str,
}

impl ShyAvoidGoal {
    pub fn cat(
        max_dist: f32,
        walk_speed_modifier: f64,
        sprint_speed_modifier: f64,
    ) -> ShyAvoidGoal {
        ShyAvoidGoal::players(
            "CatAvoidEntityGoal",
            max_dist,
            walk_speed_modifier,
            sprint_speed_modifier,
        )
    }

    pub fn ocelot(
        max_dist: f32,
        walk_speed_modifier: f64,
        sprint_speed_modifier: f64,
    ) -> ShyAvoidGoal {
        ShyAvoidGoal::players(
            "OcelotAvoidEntityGoal",
            max_dist,
            walk_speed_modifier,
            sprint_speed_modifier,
        )
    }

    fn players(
        name: &'static str,
        max_dist: f32,
        walk_speed_modifier: f64,
        sprint_speed_modifier: f64,
    ) -> ShyAvoidGoal {
        ShyAvoidGoal {
            avoid: AvoidEntityGoal::new(
                Threats::Players,
                max_dist,
                walk_speed_modifier,
                sprint_speed_modifier,
            ),
            name,
        }
    }
}

impl<C: FelineView> Goal<C> for ShyAvoidGoal {
    fn debug_name(&self) -> &'static str {
        self.name
    }

    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.avoid)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.wary() && self.avoid.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        mob.wary() && self.avoid.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.avoid.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.avoid, mob);
    }

    fn tick(&mut self, mob: &mut C) {
        self.avoid.tick(mob);
    }

    fn shy(&self) -> bool {
        true
    }
}
