use calcite_physics::{VoxelShape, collide_all};

use super::Game;
use super::entities::Member;
use crate::messages::ConnectionId;
use crate::physics::Aabb;

const Y: usize = 1;
const STEP: f64 = 1.0;

impl Game {
    pub(in crate::game) fn push_entities_up(&mut self, level: usize, grown: &VoxelShape) {
        self.push_entities_up_except(level, grown, None);
    }

    pub(in crate::game) fn push_entities_up_except(
        &mut self,
        level: usize,
        grown: &VoxelShape,
        lifted: Option<ConnectionId>,
    ) {
        let bounds = grown.bounds();
        for member in self.entities[level].members_near(&bounds) {
            match member {
                Member::Player(connection) if Some(connection) == lifted => {}
                Member::Player(connection) => {
                    let Some(area) = self
                        .player(connection)
                        .map(|player| player.bounding_box(&self.shared))
                        .filter(|area| area.intersects(&bounds))
                    else {
                        continue;
                    };
                    let height = lift_height(&area, grown);
                    let Some(peer) = self.peers.get_mut(&connection) else {
                        continue;
                    };
                    let commands = peer.commands.clone();
                    if let Some(player) = self.player_mut(connection) {
                        player.push_up(&commands, height);
                    }
                }
                Member::Entity(id) => {
                    let Some(entity) = self.entities[level]
                        .get_mut(id)
                        .filter(|entity| entity.bounding_box().intersects(&bounds))
                    else {
                        continue;
                    };
                    let height = lift_height(&entity.bounding_box(), grown);
                    let [x, y, z] = entity.body.position;
                    entity.snap_to([x, y + height, z]);
                    self.entities[level].relocate(id);
                    self.teleport_riders(level, id);
                }
            }
        }
    }
}

pub fn lift_height(area: &Aabb, grown: &VoxelShape) -> f64 {
    STEP + collide_all(Y, &area.moved([0.0, STEP, 0.0]), [grown], -STEP)
}
