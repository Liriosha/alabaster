use calcite_ai::{
    BeggarView, CombatView, Combatant, LlamaWaryView, NeutralView, Owner, TamableView,
};
use calcite_random::RandomSource;

use super::world::World;

pub const OWNER: i32 = 30;
pub const BONE: u32 = 4;
const WATER_MALUS: f32 = 8.0;
const SITTING_HEAD_X_ROT: i32 = 20;
const HEAD_X_ROT: i32 = 40;
const MIN_ANGER_TICKS: i32 = 400;
const MAX_ANGER_TICKS: i32 = 780;

pub struct Den {
    pub tame: bool,
    pub owned: bool,
    pub ordered: bool,
    pub sitting: bool,
    pub leashed: bool,
    pub water: bool,
    pub retaliates: bool,
    pub owner_hurt_by: Option<i32>,
    pub owner_hurt_by_time: i32,
    pub owner_hurt: Option<i32>,
    pub owner_hurt_time: i32,
    pub anger_end: i64,
    pub anger_target: Option<i32>,
    pub water_malus: f32,
}

impl Default for Den {
    fn default() -> Den {
        Den {
            tame: false,
            owned: false,
            ordered: false,
            sitting: false,
            leashed: false,
            water: false,
            retaliates: false,
            owner_hurt_by: None,
            owner_hurt_by_time: 0,
            owner_hurt: None,
            owner_hurt_time: 0,
            anger_end: -1,
            anger_target: None,
            water_malus: WATER_MALUS,
        }
    }
}

impl Den {
    pub fn owns(&self, target: i32) -> bool {
        self.owned && target == OWNER
    }
}

impl World {
    fn set_anger_end(&mut self, end: i64) {
        self.hunt.den.anger_end = end;
        self.events.push(format!("angerEnd {end}"));
    }

    fn angry(&self) -> bool {
        let end = self.hunt.den.anger_end;
        end > 0 && end - self.hunt.game_time > 0
    }

    pub fn angry_at_target(&self, target: &Combatant) -> bool {
        if !calcite_ai::can_attack(self, target) {
            return false;
        }
        let valid_player = target.player && !target.creative_or_spectator && !self.hunt.peaceful;
        if valid_player
            && self.hunt.universal_anger
            && self.angry()
            && self.hunt.den.anger_target.is_none()
        {
            return true;
        }
        self.hunt.den.anger_target == Some(target.glimpse.id)
    }
}

impl TamableView for World {
    fn tame(&self) -> bool {
        self.hunt.den.tame
    }

    fn ordered_to_sit(&self) -> bool {
        self.hunt.den.ordered
    }

    fn set_in_sitting_pose(&mut self, sitting: bool) {
        self.hunt.den.sitting = sitting;
        if !self.hunt.flock.flying {
            self.body.head_x_limit = if sitting {
                SITTING_HEAD_X_ROT
            } else {
                HEAD_X_ROT
            };
        }
        self.events.push(format!("sitting {sitting}"));
    }

    fn owner(&self) -> Option<Owner> {
        let den = &self.hunt.den;
        if !den.owned {
            return None;
        }
        let player = self.players.iter().find(|player| player.id == OWNER)?;
        Some(Owner {
            glimpse: player.glimpse().glimpse,
            same_level: true,
            spectator: player.spectator,
            retaliates: den.retaliates,
            hurt_by: den.owner_hurt_by,
            hurt_by_time: den.owner_hurt_by_time,
            hurt: den.owner_hurt,
            hurt_time: den.owner_hurt_time,
        })
    }

    fn passenger_or_leashed(&self) -> bool {
        self.hunt.den.leashed
    }

    fn wants_to_attack(&self, target: i32, owner: &Owner) -> bool {
        target != owner.glimpse.id
    }

    fn can_teleport_to(&mut self, _block: [i32; 3]) -> bool {
        false
    }

    fn snap_to(&mut self, position: [f64; 3]) {
        self.body.position = position;
    }
}

impl NeutralView for World {
    fn forget_current_target_and_refresh_anger(&mut self) {
        self.hunt.last_hurt_by = None;
        self.hunt.den.anger_target = None;
        self.set_target(None);
        self.set_anger_end(-1);
        let ticks = i64::from(
            self.random
                .next_int_between_inclusive(MIN_ANGER_TICKS, MAX_ANGER_TICKS),
        );
        let end = self.hunt.game_time + ticks;
        self.set_anger_end(end);
    }

    fn refresh_anger_of_kin(&mut self, _area: [f64; 6]) {}
}

impl BeggarView for World {
    fn interesting(&self, item: u32) -> bool {
        item == BONE
    }

    fn set_interested(&mut self, interested: bool) {
        self.events.push(format!("interested {interested}"));
    }
}

impl LlamaWaryView for World {
    fn llama_strength(&self, _llama: i32) -> i32 {
        0
    }
}
