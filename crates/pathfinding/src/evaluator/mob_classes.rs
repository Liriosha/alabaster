use super::Search;
use crate::path_type::PathType;
use crate::pos::floor;
use crate::tuning::tuning;
use crate::world::PathWorld;

fn dist_sqr(from: [i32; 3], to: [i32; 3]) -> f64 {
    let [dx, dy, dz] = [0, 1, 2].map(|axis| f64::from(from[axis]) - f64::from(to[axis]));
    dx * dx + dy * dy + dz * dz
}

impl<W: PathWorld> Search<'_, W> {
    pub(super) fn frog_start(&mut self) -> u32 {
        if !self.mob.body.in_water {
            return self.walk_start();
        }
        let area = self.mob.body.bounding_box;
        self.start_node([floor(area.min[0]), floor(area.min[1]), floor(area.min[2])])
    }

    pub(super) fn frog_type(&mut self, x: i32, y: i32, z: i32) -> PathType {
        if self.blocks.frog_jumps_to(self.block(x, y - 1, z)) {
            return PathType::Open;
        }
        self.amphibious_type(x, y, z)
    }

    pub(super) fn creaking_home_type(&mut self, x: i32, y: i32, z: i32) -> PathType {
        let Some(home) = self.mob.creaking_home else {
            return self.static_type(x, y, z);
        };
        let distance = dist_sqr(home, [x, y, z]);
        if distance > tuning().creaking.max_home_distance_sqr
            && distance >= dist_sqr(home, self.mob.block)
        {
            return PathType::Blocked;
        }
        self.static_type(x, y, z)
    }
}
