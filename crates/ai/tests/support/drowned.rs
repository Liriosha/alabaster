use std::collections::HashSet;

use calcite_ai::{CombatView, DrownedSteering, DrownedView, Hand, ItemHands, MobView, MoveStyle};

use super::world::World;

pub const KIN: &str = "Drowned";
pub const SEA_LEVEL: i32 = 6;

#[derive(Default)]
pub struct Reef {
    pub on: bool,
    pub searching: bool,
    pub trident: bool,
    pub wet: HashSet<i32>,
    pub rocks: HashSet<[i32; 3]>,
    pub kin: Option<i32>,
}

impl World {
    fn open(&self, block: [i32; 3]) -> bool {
        !self.stone(block) && !self.is_water(block)
    }

    pub fn amphibious_destination(&self, [x, y, z]: [i32; 3]) -> bool {
        !self.open([x, y - 1, z])
    }

    pub fn steer_drowned(&mut self) {
        if !self.hunt.reef.on {
            return;
        }
        let searching = self.hunt.reef.searching;
        let target = self.target().and_then(|id| self.combatant(id));
        let wants_to_swim = searching || target.is_some_and(|target| target.in_water);
        let rising = target
            .is_some_and(|target| target.glimpse.position[1] > self.body.position[1])
            || searching;
        let swimming = wants_to_swim && self.in_water();
        self.controls.movement.style = MoveStyle::Drowned(DrownedSteering { swimming, rising });
    }
}

impl DrownedView for World {
    fn sea_level(&self) -> i32 {
        SEA_LEVEL
    }

    fn searching_for_land(&self) -> bool {
        self.hunt.reef.searching
    }

    fn set_searching_for_land(&mut self, searching: bool) {
        self.hunt.reef.searching = searching;
    }

    fn holds_trident(&self) -> bool {
        self.hunt.reef.trident
    }

    fn is_water_block(&self, block: [i32; 3]) -> bool {
        self.is_water(block)
    }

    fn is_beach(&self, [x, y, z]: [i32; 3]) -> bool {
        self.open([x, y + 1, z]) && self.open([x, y + 2, z]) && self.stone([x, y, z])
    }

    fn path_target(&self) -> Option<[i32; 3]> {
        self.navigating
            .then(|| self.target.map(|axis| axis.floor() as i32))
    }

    fn start_using_main_hand(&mut self) {
        self.start_using_item(Hand::Main);
    }

    fn stop_using_item(&mut self) {
        ItemHands::stop_using_item(self);
    }
}
