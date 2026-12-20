use super::data::MapData;

const SIZE: i32 = 128;
const ORANGE: u8 = 15;
const BROWN: u8 = 26;
const LOW: u8 = 0;
const NORMAL: u8 = 1;
const HIGH: u8 = 2;
const LOWEST: u8 = 3;
const WAVE_SPAN: i32 = 8;
const WAVE_BANDS: i32 = 5;
const WAVE_HEIGHT: f32 = 7.0;

pub fn preview_samples(map: &MapData) -> impl Iterator<Item = [i32; 2]> {
    let scale = 1 << map.scale;
    let start_x = map.center_x / scale - SIZE / 2;
    let start_z = map.center_z / scale - SIZE / 2;
    (0..SIZE).flat_map(move |row| {
        (0..SIZE).map(move |column| [(start_x + column) * scale, (start_z + row) * scale])
    })
}

pub fn render_biome_preview(map: &mut MapData, watery: &[bool]) {
    let at = |x: i32, z: i32| watery[(z * SIZE + x) as usize];
    for x in 1..SIZE - 1 {
        for z in 1..SIZE - 1 {
            let neighbours = (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dz| (dx, dz)))
                .filter(|&(dx, dz)| (dx != 0 || dz != 0) && at(x + dx, z + dz))
                .count();
            if let Some(color) = shore_color(at(x, z), neighbours, x, z) {
                map.set_color(x, z, color);
            }
        }
    }
}

fn shore_color(watery: bool, neighbours: usize, x: i32, z: i32) -> Option<u8> {
    if watery {
        let brightness = match neighbours {
            8.. if z % 2 == 0 => wave_brightness(x, z),
            8.. => return None,
            6..=7 => NORMAL,
            2..=5 => LOW,
            _ => LOWEST,
        };
        Some(ORANGE << 2 | brightness)
    } else if neighbours > 0 {
        Some(BROWN << 2 | if neighbours > 3 { NORMAL } else { LOWEST })
    } else {
        None
    }
}

fn wave_brightness(x: i32, z: i32) -> u8 {
    let wave = (calcite_java::mth::sin(f64::from(z as f32)) * WAVE_HEIGHT) as i32;
    match (x + wave) / WAVE_SPAN % WAVE_BANDS {
        0 | 4 => LOW,
        1 | 3 => NORMAL,
        2 => HIGH,
        _ => LOWEST,
    }
}
