use calcite_ai::PlayerGlimpse;
use calcite_pathfinding::Path;

use super::set_phase_data;
use crate::game::entities::data::SynchedData;
use crate::game::entities::tick::Effect;

const BASE_FLY_SPEED: f32 = 0.6;
const LANDING_FLY_SPEED: f32 = 1.5;
const CHARGE_FLY_SPEED: f32 = 3.0;
const HOVER_FLY_SPEED: f32 = 1.0;
const BASE_TURN: f32 = 0.7;
const TURN_LIMIT: f32 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    HoldingPattern,
    StrafePlayer,
    LandingApproach,
    Landing,
    Takeoff,
    SittingFlaming,
    SittingScanning,
    SittingAttacking,
    ChargingPlayer,
    Dying,
    #[default]
    Hover,
}

const ORDER: [Phase; 11] = [
    Phase::HoldingPattern,
    Phase::StrafePlayer,
    Phase::LandingApproach,
    Phase::Landing,
    Phase::Takeoff,
    Phase::SittingFlaming,
    Phase::SittingScanning,
    Phase::SittingAttacking,
    Phase::ChargingPlayer,
    Phase::Dying,
    Phase::Hover,
];

impl Phase {
    pub fn id(self) -> i32 {
        self as i32
    }

    pub fn by_id(id: i32) -> Phase {
        usize::try_from(id)
            .ok()
            .and_then(|index| ORDER.get(index).copied())
            .unwrap_or(Phase::HoldingPattern)
    }

    pub fn sitting(self) -> bool {
        matches!(
            self,
            Phase::SittingFlaming | Phase::SittingScanning | Phase::SittingAttacking | Phase::Hover
        )
    }

    pub fn fly_speed(self) -> f32 {
        match self {
            Phase::Landing => LANDING_FLY_SPEED,
            Phase::ChargingPlayer | Phase::Dying => CHARGE_FLY_SPEED,
            Phase::Hover => HOVER_FLY_SPEED,
            _ => BASE_FLY_SPEED,
        }
    }

    pub fn turn_speed(self, horizontal_speed: f32) -> f32 {
        let rot_speed = horizontal_speed + 1.0;
        let distance = rot_speed.min(TURN_LIMIT);
        match self {
            Phase::Landing => distance / rot_speed,
            _ => BASE_TURN / distance / rot_speed,
        }
    }
}

#[derive(Default)]
pub struct Wander {
    pub path: Option<Path>,
    pub target: Option<[f64; 3]>,
    pub clockwise: bool,
}

#[derive(Default)]
pub struct Strafe {
    pub charge: i32,
    pub path: Option<Path>,
    pub target: Option<[f64; 3]>,
    pub victim: Option<PlayerGlimpse>,
    pub clockwise: bool,
}

#[derive(Default)]
pub struct Takeoff {
    pub first_tick: bool,
    pub path: Option<Path>,
    pub target: Option<[f64; 3]>,
}

#[derive(Default)]
pub struct Flaming {
    pub ticks: i32,
    pub count: i32,
    pub flame: Option<i32>,
}

#[derive(Default)]
pub struct Charge {
    pub target: Option<[f64; 3]>,
    pub since_charge: i32,
}

#[derive(Default)]
pub struct Dying {
    pub target: Option<[f64; 3]>,
    pub time: i32,
}

#[derive(Default)]
pub struct Phases {
    current: Phase,
    pub holding: Wander,
    pub strafe: Strafe,
    pub approach: Wander,
    pub landing: Option<[f64; 3]>,
    pub takeoff: Takeoff,
    pub flaming: Flaming,
    pub scanning_time: i32,
    pub attacking_ticks: i32,
    pub charge: Charge,
    pub dying: Dying,
    pub hover: Option<[f64; 3]>,
}

impl Phases {
    pub fn current(&self) -> Phase {
        self.current
    }

    pub fn set(&mut self, phase: Phase, data: &mut SynchedData, effects: &mut Vec<Effect>) {
        if phase == self.current {
            return;
        }
        self.end(effects);
        self.current = phase;
        set_phase_data(data, phase);
        self.begin();
    }

    fn end(&mut self, effects: &mut Vec<Effect>) {
        if self.current == Phase::SittingFlaming
            && let Some(flame) = self.flaming.flame.take()
        {
            effects.push(Effect::Dragon(super::DragonAct::Quench(flame)));
        }
    }

    fn begin(&mut self) {
        match self.current {
            Phase::HoldingPattern => {
                self.holding.path = None;
                self.holding.target = None;
            }
            Phase::StrafePlayer => {
                self.strafe.charge = 0;
                self.strafe.target = None;
                self.strafe.path = None;
                self.strafe.victim = None;
            }
            Phase::LandingApproach => {
                self.approach.path = None;
                self.approach.target = None;
            }
            Phase::Landing => self.landing = None,
            Phase::Takeoff => {
                self.takeoff.first_tick = true;
                self.takeoff.path = None;
                self.takeoff.target = None;
            }
            Phase::SittingFlaming => {
                self.flaming.ticks = 0;
                self.flaming.count += 1;
            }
            Phase::SittingScanning => self.scanning_time = 0,
            Phase::SittingAttacking => self.attacking_ticks = 0,
            Phase::ChargingPlayer => {
                self.charge.target = None;
                self.charge.since_charge = 0;
            }
            Phase::Dying => {
                self.dying.target = None;
                self.dying.time = 0;
            }
            Phase::Hover => self.hover = None,
        }
    }

    pub fn target(&self) -> Option<[f64; 3]> {
        match self.current {
            Phase::HoldingPattern => self.holding.target,
            Phase::StrafePlayer => self.strafe.target,
            Phase::LandingApproach => self.approach.target,
            Phase::Landing => self.landing,
            Phase::Takeoff => self.takeoff.target,
            Phase::ChargingPlayer => self.charge.target,
            Phase::Dying => self.dying.target,
            Phase::Hover => self.hover,
            Phase::SittingFlaming | Phase::SittingScanning | Phase::SittingAttacking => None,
        }
    }

    pub fn adopt_flame(&mut self, cloud: i32) {
        self.flaming.flame = Some(cloud);
    }
}
