use calcite_data::{Block, BlockState, Direction, NO_MAP_COLOR, water_map_color};
use calcite_world::{Chunk, HeightmapKind};

use super::banners::banner_at;
use super::data::{HALF_MAP_SIZE, MAP_SIZE, MapData};
use super::holders::CarrierKey;
use crate::world::Level;

const LOW: u8 = 0;
const NORMAL: u8 = 1;
const HIGH: u8 = 2;
const CEILING_HEIGHT: f64 = 100.0;
const DIRT_WEIGHT: u32 = 10;
const STONE_WEIGHT: u32 = 100;

pub struct Scanner<'a> {
    pub level: &'a Level,
    pub key: CarrierKey,
    pub name: &'a str,
    pub x: f64,
    pub z: f64,
}

struct Area {
    color: u8,
    height: f64,
    water_depth: i32,
}

#[derive(Default)]
struct ColorCount(Vec<(u8, u32)>);

impl ColorCount {
    fn add(&mut self, color: u8, count: u32) {
        match self.0.iter_mut().find(|(known, _)| *known == color) {
            Some((_, total)) => *total += count,
            None => self.0.push((color, count)),
        }
    }

    fn most_common(&self) -> u8 {
        let mut best: Option<(u8, u32)> = None;
        for &(color, count) in &self.0 {
            if best.is_none_or(|(_, top)| count > top) {
                best = Some((color, count));
            }
        }
        best.map_or(NO_MAP_COLOR, |(color, _)| color)
    }
}

fn state_named(name: &str) -> BlockState {
    Block::from_name(name)
        .expect("vanilla has this block")
        .default_state()
}

fn ceiling_area(min_x: i32, min_z: i32) -> Area {
    let mut noise = min_x.wrapping_add(min_z.wrapping_mul(231871));
    noise = noise
        .wrapping_mul(noise)
        .wrapping_mul(31287121)
        .wrapping_add(noise.wrapping_mul(11));
    let mut colors = ColorCount::default();
    if noise >> 20 & 1 == 0 {
        colors.add(state_named("minecraft:dirt").map_color(), DIRT_WEIGHT);
    } else {
        colors.add(state_named("minecraft:stone").map_color(), STONE_WEIGHT);
    }
    Area {
        color: colors.most_common(),
        height: CEILING_HEIGHT,
        water_depth: 0,
    }
}

fn state_for_fluid(state: BlockState) -> BlockState {
    let fluid = state.fluid_state();
    if !fluid.is_empty() && !state.is_face_sturdy(Direction::Up) {
        return fluid.legacy_block();
    }
    state
}

fn water_brightness(water_depth: i32, parity: i32) -> u8 {
    let diff = f64::from(water_depth) * 0.1 + f64::from(parity) * 0.2;
    if diff < 0.5 {
        HIGH
    } else if diff > 0.9 {
        LOW
    } else {
        NORMAL
    }
}

fn slope_brightness(height: f64, previous: f64, scale: i32, parity: i32) -> u8 {
    let diff = (height - previous) * 4.0 / f64::from(scale + 4) + (f64::from(parity) - 0.5) * 0.4;
    if diff > 0.6 {
        HIGH
    } else if diff < -0.6 {
        LOW
    } else {
        NORMAL
    }
}

pub struct ScanCursor {
    player: [i32; 2],
    radius: i32,
    step: i32,
    img_x: i32,
    img_y: i32,
    in_column: bool,
    consecutive: bool,
    previous: f64,
    absent: Vec<(i32, i32)>,
}

impl ScanCursor {
    pub fn give_up(&mut self, chunk: (i32, i32)) {
        self.absent.push(chunk);
    }
}

impl MapData {
    pub fn start_scan(&mut self, scanner: &Scanner) -> Option<ScanCursor> {
        let level = scanner.level;
        if level.name != self.dimension {
            return None;
        }
        let scale = 1 << self.scale;
        let player_x =
            (scanner.x - f64::from(self.center_x)).floor() as i32 / scale + HALF_MAP_SIZE;
        let player_y =
            (scanner.z - f64::from(self.center_z)).floor() as i32 / scale + HALF_MAP_SIZE;
        let mut radius = MAP_SIZE / scale;
        if level.dimension_type.has_ceiling {
            radius /= 2;
        }
        let holder = self.holding_player(scanner.key, scanner.name);
        holder.step += 1;
        let img_x = player_x - radius + 1;
        Some(ScanCursor {
            player: [player_x, player_y],
            radius,
            step: holder.step,
            img_x,
            img_y: 0,
            in_column: false,
            consecutive: false,
            previous: 0.0,
            absent: Vec::new(),
        })
    }

    pub fn scan(&mut self, level: &Level, cursor: &mut ScanCursor) -> Option<(i32, i32)> {
        let scale = 1 << self.scale;
        let [player_x, player_y] = cursor.player;
        let radius = cursor.radius;
        while cursor.img_x < player_x + radius {
            let img_x = cursor.img_x;
            if !cursor.in_column {
                if (img_x & 15) != (cursor.step & 15) && !cursor.consecutive {
                    cursor.img_x += 1;
                    continue;
                }
                cursor.in_column = true;
                cursor.consecutive = false;
                cursor.previous = 0.0;
                cursor.img_y = player_y - radius - 1;
            }
            while cursor.img_y < player_y + radius {
                let img_y = cursor.img_y;
                if (0..MAP_SIZE).contains(&img_x) && (-1..MAP_SIZE).contains(&img_y) {
                    let min_x = (self.center_x / scale + img_x - HALF_MAP_SIZE) * scale;
                    let min_z = (self.center_z / scale + img_y - HALF_MAP_SIZE) * scale;
                    let at = (min_x >> 4, min_z >> 4);
                    match level.loaded_chunk(at.0, at.1) {
                        Some(chunk) => {
                            let area = self.sample_area(level, chunk, min_x, min_z, scale);
                            self.paint(cursor, area, [img_x, img_y]);
                        }
                        None if !cursor.absent.contains(&at) => return Some(at),
                        None => {}
                    }
                }
                cursor.img_y += 1;
            }
            cursor.in_column = false;
            cursor.img_x += 1;
        }
        None
    }

    fn paint(&mut self, cursor: &mut ScanCursor, area: Area, [img_x, img_y]: [i32; 2]) {
        let [player_x, player_y] = cursor.player;
        let radius = cursor.radius;
        let distance = (img_x - player_x).pow(2) + (img_y - player_y).pow(2);
        let parity = (img_x + img_y) & 1;
        let brightness = if area.color == water_map_color() {
            water_brightness(area.water_depth, parity)
        } else {
            slope_brightness(area.height, cursor.previous, 1 << self.scale, parity)
        };
        cursor.previous = area.height;
        let dither_black = distance > (radius - 2) * (radius - 2);
        if img_y >= 0 && distance < radius * radius && (!dither_black || parity != 0) {
            cursor.consecutive |= self.update_color(img_x, img_y, area.color << 2 | brightness);
        }
    }

    fn sample_area(
        &mut self,
        level: &Level,
        chunk: &Chunk,
        min_x: i32,
        min_z: i32,
        scale: i32,
    ) -> Area {
        if level.dimension_type.has_ceiling {
            return ceiling_area(min_x, min_z);
        }
        let mut colors = ColorCount::default();
        let mut height = 0.0;
        let mut water_depth = 0;
        for dx in 0..scale {
            for dz in 0..scale {
                let (x, z) = (min_x + dx, min_z + dz);
                let (state, column_y) = column_top(level, chunk, x, z, &mut water_depth);
                self.check_banners(x, z, &|pos| banner_at(level, pos));
                height += f64::from(column_y) / f64::from(scale * scale);
                colors.add(state.map_color(), 1);
            }
        }
        Area {
            color: colors.most_common(),
            height,
            water_depth: water_depth / (scale * scale),
        }
    }
}

fn column_top(
    level: &Level,
    chunk: &Chunk,
    x: i32,
    z: i32,
    water_depth: &mut i32,
) -> (BlockState, i32) {
    let (local_x, local_z) = ((x & 15) as usize, (z & 15) as usize);
    let min_y = level.min_y();
    let mut column_y = chunk.height(HeightmapKind::WorldSurface, local_x, local_z) + 1;
    if column_y <= min_y {
        return (state_named("minecraft:bedrock"), column_y);
    }
    let mut state;
    loop {
        column_y -= 1;
        state = chunk.block(local_x, column_y, local_z);
        if state.map_color() != NO_MAP_COLOR || column_y <= min_y {
            break;
        }
    }
    if column_y > min_y && !state.fluid_state().is_empty() {
        let mut solid_y = column_y - 1;
        loop {
            let below = chunk.block(local_x, solid_y, local_z);
            solid_y -= 1;
            *water_depth += 1;
            if solid_y <= min_y || below.fluid_state().is_empty() {
                break;
            }
        }
        state = state_for_fluid(state);
    }
    (state, column_y)
}
