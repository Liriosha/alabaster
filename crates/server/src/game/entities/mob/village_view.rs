use calcite_ai::{VillageView, VillageWalkerView};
use calcite_random::LegacyRandom;
use calcite_world::{HeightmapKind, Occupancy};

use super::doors::wooden_door;
use super::view::MobCtx;
use crate::game::spawning::is_village_poi;

impl MobCtx<'_> {
    fn pois(
        &self,
        center: [i32; 3],
        radius: i32,
        predicate: &impl Fn(u16) -> bool,
    ) -> Vec<[i32; 3]> {
        let level = &self.me.world.levels[self.me.level];
        level
            .poi
            .borrow_mut()
            .in_range(predicate, center, radius, Occupancy::IsOccupied)
            .into_iter()
            .map(|record| record.pos)
            .collect()
    }
}

impl VillageView for MobCtx<'_> {
    fn sections_to_village(&mut self, [x, y, z]: [i32; 3]) -> i32 {
        self.me.world.levels[self.me.level]
            .poi
            .borrow()
            .sections_to_village((x, y, z), &is_village_poi)
    }

    fn level_random(&mut self) -> &mut LegacyRandom {
        self.level_random
    }

    fn occupied_pois(&mut self, center: [i32; 3], radius: i32) -> Vec<[i32; 3]> {
        self.pois(center, radius, &|_| true)
    }

    fn village_pois(&mut self, center: [i32; 3], radius: i32) -> Vec<[i32; 3]> {
        self.pois(center, radius, &is_village_poi)
    }

    fn surface(&self, x: i32, z: i32) -> i32 {
        self.me.world.levels[self.me.level].height(HeightmapKind::MotionBlockingNoLeaves, x, z)
    }

    fn villagers_wanting_golem(&self, inflate: f64) -> Vec<[f64; 3]> {
        MobCtx::villagers_wanting_golem(self, inflate)
    }

    fn set_can_open_doors(&mut self, open: bool) {
        self.navigation.path.set_can_open_doors(open);
    }

    fn create_path_to_block(&mut self, block: [i32; 3], accuracy: i32) -> Option<Vec<[i32; 3]>> {
        let created = self.navigate(|path, view, cache, walker| {
            path.create_path_to(view, Some(cache), walker, block, accuracy)
        });
        let nodes = created.as_ref().map(|path| {
            (0..path.node_count())
                .map(|index| path.node(index))
                .map(|node| [node.x, node.y, node.z])
                .collect()
        });
        self.navigation.created = created;
        nodes
    }

    fn follow_block_path(&mut self, speed: f64) {
        let created = self.navigation.created.take();
        self.navigate(|path, view, _, walker| path.move_to(view, walker, created, speed));
    }

    fn navigation_target(&self) -> Option<[i32; 3]> {
        self.navigation.path.target_pos()
    }

    fn width(&self) -> f32 {
        self.me.size.width
    }

    fn is_wooden_door_at(&self, block: [i32; 3]) -> bool {
        wooden_door(self.me.world.block_state(self.me.level, block))
    }
}

impl VillageWalkerView for MobCtx<'_> {
    fn can_deal_with_doors(&self) -> bool {
        self.breaks_doors
    }
}
