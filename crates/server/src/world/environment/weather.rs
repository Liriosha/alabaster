use calcite_data::{AttributeEntry, EnvValue, Operation, env_ids as ids};

const NIGHT_SKY_LIGHT: [f32; 3] = [0.48, 0.48, 1.0];

struct WeatherLook {
    sky_gray: (f32, f32),
    fog: [f32; 3],
    cloud_gray: (f32, f32),
    light_alpha: f32,
}

const RAIN: WeatherLook = WeatherLook {
    sky_gray: (0.6, 0.75),
    fog: [0.5, 0.5, 0.6],
    cloud_gray: (0.24, 0.5),
    light_alpha: 0.3125,
};
const THUNDER: WeatherLook = WeatherLook {
    sky_gray: (0.24, 0.94),
    fog: [0.25, 0.25, 0.3],
    cloud_gray: (0.095, 0.94),
    light_alpha: 0.527_343_75,
};

fn channel(value: f32) -> f32 {
    calcite_java::mth::floor(f64::from(value * 255.0)) as f32 / 255.0
}

fn entry(attribute: usize, operation: Operation, argument: EnvValue) -> AttributeEntry {
    AttributeEntry {
        attribute,
        operation,
        argument,
    }
}

fn entries(look: &WeatherLook) -> Vec<AttributeEntry> {
    let fog = look.fog.map(channel);
    let night = NIGHT_SKY_LIGHT.map(channel);
    vec![
        entry(
            ids::SKY_COLOR,
            Operation::BlendToGray,
            EnvValue::GrayBlend(look.sky_gray.0, look.sky_gray.1),
        ),
        entry(ids::FOG_COLOR, Operation::Multiply, EnvValue::Rgb(fog)),
        entry(
            ids::CLOUD_COLOR,
            Operation::BlendToGray,
            EnvValue::GrayBlend(look.cloud_gray.0, look.cloud_gray.1),
        ),
        entry(
            ids::SKY_LIGHT_LEVEL,
            Operation::AlphaBlend,
            EnvValue::FloatAlpha(4.0, look.light_alpha),
        ),
        entry(
            ids::SKY_LIGHT_COLOR,
            Operation::AlphaBlend,
            EnvValue::Argb([night[0], night[1], night[2], channel(look.light_alpha)]),
        ),
        entry(
            ids::SKY_LIGHT_FACTOR,
            Operation::AlphaBlend,
            EnvValue::FloatAlpha(0.24, look.light_alpha),
        ),
        entry(
            ids::STAR_BRIGHTNESS,
            Operation::Override,
            EnvValue::Float(0.0),
        ),
        entry(
            ids::SUNRISE_SUNSET_COLOR,
            Operation::Multiply,
            EnvValue::Argb([fog[0], fog[1], fog[2], channel(1.0)]),
        ),
        entry(
            ids::BEES_STAY_IN_HIVE,
            Operation::Override,
            EnvValue::Bool(true),
        ),
    ]
}

pub struct WeatherEntries {
    pub rain: Vec<AttributeEntry>,
    pub thunder: Vec<AttributeEntry>,
}

impl WeatherEntries {
    pub fn new() -> WeatherEntries {
        WeatherEntries {
            rain: entries(&RAIN),
            thunder: entries(&THUNDER),
        }
    }

    pub fn attributes(&self) -> impl Iterator<Item = usize> + '_ {
        self.rain.iter().map(|entry| entry.attribute)
    }
}
