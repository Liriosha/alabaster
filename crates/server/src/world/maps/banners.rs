use calcite_data::{banner_decoration, banner_dye};
use calcite_protocol::Component;

use super::data::MapData;
use super::decorations::Placement;
use crate::game::component::encode;
use crate::world::Level;
use crate::world::block_entities::Data;

const TRACKED_DECORATION_LIMIT: i32 = 256;
const HALF_SIZE: f64 = 63.0;
const BANNER_ROTATION: f64 = 180.0;

#[derive(Clone, Debug, PartialEq)]
pub struct MapBanner {
    pub pos: [i32; 3],
    pub dye: usize,
    pub name: Option<Component>,
}

impl MapBanner {
    pub fn id(&self) -> String {
        let [x, y, z] = self.pos;
        format!("banner-{x},{y},{z}")
    }

    pub fn decoration(&self) -> u32 {
        banner_decoration(self.dye)
    }
}

pub fn banner_at(level: &Level, pos: [i32; 3]) -> Option<MapBanner> {
    let entity = level.block_entity(pos)?;
    let Data::Banner(banner) = &entity.data else {
        return None;
    };
    Some(MapBanner {
        pos,
        dye: banner_dye(entity.state.block())?,
        name: banner
            .name
            .as_ref()
            .map(|name| Component::Tag(encode(name))),
    })
}

impl MapData {
    pub fn toggle_banner(
        &mut self,
        banner: Option<MapBanner>,
        pos: [i32; 3],
        game_time: i64,
    ) -> bool {
        let x = f64::from(pos[0]) + 0.5;
        let z = f64::from(pos[2]) + 0.5;
        let scale = f64::from(1 << self.scale);
        let x_delta = (x - f64::from(self.center_x)) / scale;
        let y_delta = (z - f64::from(self.center_z)) / scale;
        if !(x_delta >= -HALF_SIZE
            && y_delta >= -HALF_SIZE
            && x_delta <= HALF_SIZE
            && y_delta <= HALF_SIZE)
        {
            return false;
        }
        let Some(banner) = banner else {
            return false;
        };
        let id = banner.id();
        if self.banners.get(&id) == Some(&banner) {
            self.banners.remove(&id);
            self.remove_decoration(&id);
            self.set_dirty();
            return true;
        }
        if self.is_tracked_count_over_limit(TRACKED_DECORATION_LIMIT) {
            return false;
        }
        self.banners.insert(id.clone(), banner.clone());
        self.add_decoration(Placement {
            kind: banner.decoration(),
            game_time: Some(game_time),
            key: &id,
            x,
            z,
            y_rot: BANNER_ROTATION,
            name: banner.name,
        });
        self.set_dirty();
        true
    }

    pub fn check_banners(
        &mut self,
        x: i32,
        z: i32,
        banner_at: &dyn Fn([i32; 3]) -> Option<MapBanner>,
    ) {
        if self.banners.is_empty() {
            return;
        }
        let gone: Vec<String> = self
            .banners
            .iter()
            .filter(|(_, expected)| expected.pos[0] == x && expected.pos[2] == z)
            .filter(|(_, expected)| banner_at(expected.pos).as_ref() != Some(*expected))
            .map(|(id, _)| id.clone())
            .collect();
        for id in gone {
            self.banners.remove(&id);
            self.remove_decoration(&id);
            self.set_dirty();
        }
    }

    pub(super) fn load_banner(&mut self, banner: MapBanner) {
        let id = banner.id();
        self.banners.insert(id.clone(), banner.clone());
        self.add_decoration(Placement {
            kind: banner.decoration(),
            game_time: None,
            key: &id,
            x: f64::from(banner.pos[0]),
            z: f64::from(banner.pos[2]),
            y_rot: BANNER_ROTATION,
            name: banner.name,
        });
    }
}
