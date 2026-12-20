use calcite_ai::SpearUserView;
use calcite_items::EquipmentSlot;

use super::state;
use super::view::MobCtx;

const DEFAULT_CHARGE: f32 = 1.0;
const CHARGERS: [(&str, f32); 2] = [
    ("minecraft:zombie_horse", 1.4),
    ("minecraft:camel_husk", 4.0),
];

impl SpearUserView for MobCtx<'_> {
    fn kinetic_use_duration(&self) -> Option<i32> {
        let weapon = self.item_in(EquipmentSlot::MainHand)?.kinetic_weapon()?;
        Some(weapon.delay_ticks + weapon.damage.map_or(0, |damage| damage.max_duration_ticks))
    }

    fn charge_speed_modifier(&self) -> f32 {
        let Some(vehicle) = self.vehicle else {
            return DEFAULT_CHARGE;
        };
        let Some(root) = self
            .store
            .get(self.store.root_vehicle(vehicle))
            .filter(|root| state(root).is_some_and(|mob| mob.kind.is_mob()))
        else {
            return DEFAULT_CHARGE;
        };
        let name = root.definition().name;
        CHARGERS
            .iter()
            .find(|(kind, _)| *kind == name)
            .map_or(DEFAULT_CHARGE, |(_, charge)| *charge)
    }

    fn is_passenger(&self) -> bool {
        self.vehicle.is_some()
    }
}
