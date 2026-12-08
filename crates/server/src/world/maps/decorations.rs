use calcite_data::map_decoration_kind;
use calcite_protocol::Component;
use calcite_protocol::play::WireDecoration;

use super::data::MapData;
use super::kinds::DecorationKinds;

const HALF_SIZE: f32 = 63.0;
const RANGE_LIMIT: f32 = 320.0;
const ROTATION_STEP: f64 = 8.0;
const ROTATIONS: f64 = 16.0;
const FULL_TURN: f64 = 360.0;
const NETHER_SPIN_TICKS: i64 = 10;
const NETHER: &str = "minecraft:the_nether";

#[derive(Clone, Debug, PartialEq)]
pub struct MapDecoration {
    pub kind: u32,
    pub x: i8,
    pub y: i8,
    pub rotation: i8,
    pub name: Option<Component>,
}

impl MapDecoration {
    pub fn wire(&self) -> WireDecoration<'_> {
        WireDecoration {
            kind: self.kind,
            x: self.x,
            y: self.y,
            rotation: self.rotation,
            name: self.name.as_ref(),
        }
    }
}

#[derive(Clone, Default)]
pub struct Decorations {
    entries: Vec<(String, MapDecoration)>,
    tracked: i32,
}

impl Decorations {
    pub fn tracked_count(&self) -> i32 {
        self.tracked
    }

    pub fn contains(&self, key: &str) -> bool {
        self.entries.iter().any(|(known, _)| known == key)
    }

    pub fn values(&self) -> impl Iterator<Item = &MapDecoration> {
        self.entries.iter().map(|(_, decoration)| decoration)
    }

    fn put(&mut self, key: &str, decoration: MapDecoration) -> Option<MapDecoration> {
        match self.entries.iter_mut().find(|(known, _)| known == key) {
            Some((_, old)) => Some(std::mem::replace(old, decoration)),
            None => {
                self.entries.push((key.to_owned(), decoration));
                None
            }
        }
    }

    fn remove(&mut self, key: &str) -> Option<MapDecoration> {
        let index = self.entries.iter().position(|(known, _)| known == key)?;
        Some(self.entries.remove(index).1)
    }
}

pub struct Placement<'a> {
    pub kind: u32,
    pub game_time: Option<i64>,
    pub key: &'a str,
    pub x: f64,
    pub z: f64,
    pub y_rot: f64,
    pub name: Option<Component>,
}

fn tracks_count(kind: u32) -> bool {
    map_decoration_kind(kind).is_some_and(|kind| kind.track_count)
}

impl MapData {
    pub fn remove_decoration(&mut self, key: &str) {
        if let Some(decoration) = self.decorations.remove(key)
            && tracks_count(decoration.kind)
        {
            self.decorations.tracked -= 1;
        }
        self.set_decorations_dirty();
    }

    pub fn add_decoration(&mut self, placement: Placement) {
        let scaling = (1 << self.scale) as f32;
        let x_delta = (placement.x - f64::from(self.center_x)) as f32 / scaling;
        let y_delta = (placement.z - f64::from(self.center_z)) as f32 / scaling;
        let Some((kind, x, y, rotation)) = self.decoration_location(
            placement.kind,
            placement.game_time,
            placement.y_rot,
            x_delta,
            y_delta,
        ) else {
            self.remove_decoration(placement.key);
            return;
        };
        let decoration = MapDecoration {
            kind,
            x,
            y,
            rotation: rotation & 15,
            name: placement.name,
        };
        let previous = self.decorations.put(placement.key, decoration.clone());
        if previous.as_ref() != Some(&decoration) {
            if previous.is_some_and(|previous| tracks_count(previous.kind)) {
                self.decorations.tracked -= 1;
            }
            if tracks_count(kind) {
                self.decorations.tracked += 1;
            }
            self.set_decorations_dirty();
        }
    }

    fn decoration_location(
        &self,
        kind: u32,
        game_time: Option<i64>,
        y_rot: f64,
        x_delta: f32,
        y_delta: f32,
    ) -> Option<(u32, i8, i8, i8)> {
        let x = clamp_map_coordinate(x_delta);
        let y = clamp_map_coordinate(y_delta);
        let kinds = DecorationKinds::get();
        if kind == kinds.player {
            let kind = if is_inside_map(x_delta, y_delta) {
                kind
            } else {
                self.decoration_for_player_outside_map(x_delta, y_delta, kinds)?
            };
            return Some((kind, x, y, self.rotation(game_time, y_rot)));
        }
        if !is_inside_map(x_delta, y_delta) && !self.unlimited_tracking {
            return None;
        }
        Some((kind, x, y, self.rotation(game_time, y_rot)))
    }

    fn rotation(&self, game_time: Option<i64>, y_rot: f64) -> i8 {
        if let Some(game_time) = game_time.filter(|_| self.dimension == NETHER) {
            let spin = (game_time / NETHER_SPIN_TICKS) as i32;
            let mixed = spin
                .wrapping_mul(spin)
                .wrapping_mul(34187121)
                .wrapping_add(spin.wrapping_mul(121));
            return (mixed >> 15 & 15) as i8;
        }
        let adjusted = if y_rot < 0.0 {
            y_rot - ROTATION_STEP
        } else {
            y_rot + ROTATION_STEP
        };
        (adjusted * ROTATIONS / FULL_TURN) as i32 as i8
    }

    fn decoration_for_player_outside_map(
        &self,
        x_delta: f32,
        y_delta: f32,
        kinds: &DecorationKinds,
    ) -> Option<u32> {
        if x_delta.abs() < RANGE_LIMIT && y_delta.abs() < RANGE_LIMIT {
            return Some(kinds.player_off_map);
        }
        self.unlimited_tracking.then_some(kinds.player_off_limits)
    }

    pub fn decoration_list(&self) -> impl Iterator<Item = &MapDecoration> {
        self.decorations.values()
    }
}

pub fn is_inside_map(x_delta: f32, y_delta: f32) -> bool {
    x_delta >= -HALF_SIZE && y_delta >= -HALF_SIZE && x_delta <= HALF_SIZE && y_delta <= HALF_SIZE
}

fn clamp_map_coordinate(delta: f32) -> i8 {
    if delta <= -HALF_SIZE {
        return i8::MIN;
    }
    if delta >= HALF_SIZE {
        return i8::MAX;
    }
    (f64::from(delta * 2.0) + 0.5) as i32 as i8
}
