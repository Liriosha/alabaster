use std::sync::LazyLock;

use calcite_ai::brain::poi_sensors::{BedSeer, SecondaryPoiSeer};
use calcite_data::entity_data_ids::VILLAGER_DATA_VILLAGER_DATA;
use calcite_data::{poi_types, professions};
use calcite_world::Occupancy;

use super::view::MobCtx;
use super::villager::VillagerData;

const HOME: &str = "minecraft:home";

pub(super) static HOME_POI: LazyLock<u16> = LazyLock::new(|| {
    poi_types()
        .iter()
        .position(|kind| kind.name == HOME)
        .expect("vanilla has the home poi") as u16
});

impl BedSeer for MobCtx<'_> {
    fn homes_in_range(&mut self, radius: i32) -> Vec<([i32; 3], i32)> {
        let center = self.me.body.block_position();
        let homes = self.me.world.levels[self.me.level]
            .poi
            .borrow_mut()
            .in_range(&|kind| kind == *HOME_POI, center, radius, Occupancy::Any);
        homes
            .into_iter()
            .map(|record| {
                (
                    record.pos,
                    poi_types()[usize::from(record.kind)].valid_range,
                )
            })
            .collect()
    }

    fn path_to_any(&mut self, targets: &[[i32; 3]], reach: i32) -> Option<([i32; 3], bool)> {
        let path = self.navigate(|path, view, cache, walker| {
            path.create_path_to_any(view, Some(cache), walker, targets, reach)
        })?;
        Some((path.target(), path.can_reach()))
    }

    fn poi_at(&mut self, pos: [i32; 3]) -> bool {
        self.me.world.levels[self.me.level]
            .poi
            .borrow_mut()
            .type_at(pos)
            .is_some()
    }
}

impl SecondaryPoiSeer for MobCtx<'_> {
    fn secondary_poi_at(&self, pos: [i32; 3]) -> bool {
        let profession = VillagerData::of(self.data, VILLAGER_DATA_VILLAGER_DATA).profession;
        let block = self.me.world.block_state(self.me.level, pos).block().id();
        professions()[profession as usize]
            .secondary_poi
            .contains(&u32::from(block))
    }
}
