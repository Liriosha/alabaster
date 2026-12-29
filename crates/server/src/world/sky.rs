use calcite_data::{DimensionType, env_ids};

use super::Level;

const OPEN_SKY: i32 = 15;

const DEFAULT_SKY_LIGHT: f32 = 15.0;
const DARK_SKY: i32 = 4;
const DARKNESS_OFFSET: f32 = 0.5;
const WORLD_BOUND: i32 = 30_000_000;
const OUTSIDE_BRIGHTNESS: i32 = 15;

pub trait LightReader {
    fn raw_brightness_at(&self, pos: [i32; 3], sky_darken: i32) -> i32;
    fn sky_darkening(&self) -> i32;
    fn dimension(&self) -> &'static DimensionType;

    fn max_local_raw_brightness(&self, pos: [i32; 3]) -> i32 {
        self.max_local_raw_brightness_with(pos, self.sky_darkening())
    }

    fn max_local_raw_brightness_with(&self, pos: [i32; 3], sky_darken: i32) -> i32 {
        let inside = |value: i32| (-WORLD_BOUND..WORLD_BOUND).contains(&value);
        if inside(pos[0]) && inside(pos[2]) {
            self.raw_brightness_at(pos, sky_darken)
        } else {
            OUTSIDE_BRIGHTNESS
        }
    }

    fn light_magic_value(&self, pos: [i32; 3]) -> f32 {
        let ambient = self.dimension().ambient_light;
        let raw = self.max_local_raw_brightness(pos) as f32 / DEFAULT_SKY_LIGHT;
        let curved = raw / (4.0 - 3.0 * raw);
        curved + ambient * (1.0 - curved)
    }

    fn pathfinding_cost_from_light(&self, pos: [i32; 3]) -> f32 {
        self.light_magic_value(pos) - DARKNESS_OFFSET
    }
}

impl LightReader for Level {
    fn raw_brightness_at(&self, pos: [i32; 3], sky_darken: i32) -> i32 {
        self.raw_brightness(pos, sky_darken)
    }

    fn sky_darkening(&self) -> i32 {
        self.sky_darken
    }

    fn dimension(&self) -> &'static DimensionType {
        self.dimension_type
    }
}

impl Level {
    pub fn update_sky_brightness(&mut self) {
        self.sky_darken =
            (DEFAULT_SKY_LIGHT - self.dimension_attribute(env_ids::SKY_LIGHT_LEVEL).float()) as i32;
    }

    pub fn is_bright_outside(&self) -> bool {
        !self.dimension_type.has_fixed_time && self.sky_darken < DARK_SKY
    }

    pub fn is_dark_outside(&self) -> bool {
        !self.dimension_type.has_fixed_time && self.sky_darken >= DARK_SKY
    }

    pub fn can_see_sky(&self, pos: [i32; 3]) -> bool {
        self.brightness(calcite_lighting::LightLayer::Sky, pos) >= OPEN_SKY
    }

    pub fn is_thundering(&self) -> bool {
        self.weather.is_thundering()
    }
}
