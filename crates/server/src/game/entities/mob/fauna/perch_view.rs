use calcite_ai::{Followee, FollowerView, PerchView, Seat, ShoulderRiderView, TamableView};
use calcite_data::ShapeRule;
use calcite_data::entity_data_ids::TAMABLE_ANIMAL_DATA_FLAGS_ID;
use calcite_protocol::play::EntityValue;

use super::super::view::{MobCtx, entity_glimpse};
use super::super::{is_mob, state};
use super::parrot::RIDE_COOLDOWN;
use crate::game::entities::data::INVISIBLE_FLAG;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::world::interaction::has_tag;

const LOGS: &str = "minecraft:logs";
const PERCH_REACH: [i32; 3] = [3, 6, 3];

fn followee(entity: &Entity) -> Followee {
    let look_wanted = state(entity).map_or(entity.body.position, |mob| mob.controls.look.wanted());
    Followee {
        glimpse: entity_glimpse(entity),
        invisible: entity.data.flag(INVISIBLE_FLAG),
        look_wanted,
    }
}

impl MobCtx<'_> {
    fn perchable(&self, pos: [i32; 3]) -> bool {
        let [x, y, z] = pos;
        let below = self.me.world.block_state(self.me.level, [x, y - 1, z]);
        let sits = below.block().shape_rule() == ShapeRule::Leaves || has_tag(below, LOGS);
        sits && self.me.world.block_state(self.me.level, pos).is_air()
            && self
                .me
                .world
                .block_state(self.me.level, [x, y + 1, z])
                .is_air()
    }
}

impl PerchView for MobCtx<'_> {
    fn tree_perch(&self) -> Option<[f64; 3]> {
        let here = self.me.body.block_position();
        let position = self.me.body.position;
        let [low, high] = [-1.0, 1.0].map(|sign| {
            std::array::from_fn::<i32, 3, _>(|axis| {
                (position[axis] + sign * f64::from(PERCH_REACH[axis])).floor() as i32
            })
        });
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    let pos = [x, y, z];
                    if pos != here && self.perchable(pos) {
                        return Some([f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]);
                    }
                }
            }
        }
        None
    }
}

impl ShoulderRiderView for MobCtx<'_> {
    fn owner_seat(&self) -> Option<Seat> {
        let owner = self.owner()?;
        let keeper = self
            .keepers
            .iter()
            .find(|keeper| keeper.id == owner.glimpse.id)?;
        let perch = keeper.perch;
        Some(Seat {
            glimpse: owner.glimpse,
            spectator: owner.spectator,
            flying: perch.flying,
            in_water: perch.in_water,
            in_powder_snow: perch.in_powder_snow,
        })
    }

    fn can_sit_on_shoulder(&self) -> bool {
        self.tick_count > RIDE_COOLDOWN
    }

    fn in_sitting_pose(&self) -> bool {
        matches!(self.pending(TAMABLE_ANIMAL_DATA_FLAGS_ID), EntityValue::Byte(flags) if flags & 1 != 0)
    }

    fn sit_on_shoulder(&mut self, owner: i32) -> bool {
        let takes = self
            .keepers
            .iter()
            .any(|keeper| keeper.id == owner && keeper.perch.takes_rider);
        if takes {
            self.effects
                .push(Effect::Perch(owner, Box::new(self.me.body.clone())));
        }
        takes
    }
}

impl FollowerView for MobCtx<'_> {
    fn followable_mobs(&self, inflate: f64) -> Vec<Followee> {
        let area = self.me.body.area(self.me.size).inflate([inflate; 3]);
        self.store
            .search(&area)
            .into_iter()
            .filter_map(|id| self.store.get(id))
            .filter(|entity| entity.id != self.id && entity.kind != self.kind && is_mob(entity))
            .map(followee)
            .collect()
    }

    fn followee(&self, id: i32) -> Option<Followee> {
        self.store
            .get(id)
            .filter(|entity| is_mob(entity))
            .map(followee)
    }
}
