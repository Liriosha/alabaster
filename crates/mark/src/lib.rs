use serde::Deserialize;

const CHANNELS: usize = 4;
const OPAQUE: f32 = 255.0;
const MAX_SAMPLES: u32 = 16;
const MAX_PIXELS: u32 = 256;

pub fn validate_pixels(pixels: u32) -> Result<(), String> {
    if (1..=MAX_PIXELS).contains(&pixels) {
        Ok(())
    } else {
        Err(format!("icon sizes must be 1 to {MAX_PIXELS} pixels"))
    }
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Mark {
    pub samples: u32,
    pub canvas: f32,
    pub size: f32,
    pub corner: f32,
    pub tilt: f32,
    pub grid: f32,
    pub bar_corner: f32,
    pub colour: u32,
    pub sign: u32,
    pub bars: Vec<[f32; 4]>,
}

impl Mark {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=MAX_SAMPLES).contains(&self.samples) {
            return Err(format!("mark samples must be 1 to {MAX_SAMPLES}"));
        }
        if self.canvas <= 0.0
            || self.size <= 0.0
            || self.grid <= 0.0
            || self.corner < 0.0
            || self.bar_corner < 0.0
        {
            return Err("mark sizes must be above 0".to_owned());
        }
        Ok(())
    }

    pub fn rgba(&self, pixels: u32) -> Vec<u8> {
        let count = pixels as usize;
        let step = self.canvas / pixels as f32;
        let (sin, cos) = (-self.tilt).to_radians().sin_cos();
        let half = self.size / 2.0;
        let unit = self.size / self.grid;
        let samples = self.samples as f32;
        let total = samples * samples;
        let mut rgba = vec![0; count * count * CHANNELS];
        for (index, pixel) in rgba.as_chunks_mut::<CHANNELS>().0.iter_mut().enumerate() {
            let (column, row) = ((index % count) as f32, (index / count) as f32);
            let (mut face, mut sign) = (0.0, 0.0);
            for sample in 0..self.samples * self.samples {
                let x = (column + ((sample % self.samples) as f32 + 0.5) / samples) * step
                    - self.canvas / 2.0;
                let y = (row + ((sample / self.samples) as f32 + 0.5) / samples) * step
                    - self.canvas / 2.0;
                let (local_x, local_y) = (x * cos - y * sin + half, x * sin + y * cos + half);
                if !inside(
                    local_x,
                    local_y,
                    [0.0, 0.0, self.size, self.size],
                    self.corner,
                ) {
                    continue;
                }
                if self
                    .bars
                    .iter()
                    .any(|&bar| inside(local_x / unit, local_y / unit, bar, self.bar_corner))
                {
                    sign += 1.0;
                } else {
                    face += 1.0;
                }
            }
            let covered = face + sign;
            if covered > 0.0 {
                for (channel, shift) in pixel.iter_mut().zip([16, 8, 0]) {
                    let mixed = (face * channel_of(self.colour, shift)
                        + sign * channel_of(self.sign, shift))
                        / covered;
                    *channel = mixed.round() as u8;
                }
                pixel[3] = (covered / total * OPAQUE).round() as u8;
            }
        }
        rgba
    }
}

fn channel_of(colour: u32, shift: u32) -> f32 {
    ((colour >> shift) & 0xff) as f32
}

fn inside(x: f32, y: f32, [left, top, width, height]: [f32; 4], radius: f32) -> bool {
    let radius = radius.min(width / 2.0).min(height / 2.0);
    let dx = (left + radius - x)
        .max(x - (left + width - radius))
        .max(0.0);
    let dy = (top + radius - y).max(y - (top + height - radius)).max(0.0);
    x >= left
        && x <= left + width
        && y >= top
        && y <= top + height
        && dx * dx + dy * dy <= radius * radius
}
