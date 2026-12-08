use std::sync::OnceLock;

use calcite_data::Block;
use serde::Deserialize;

const FILE: &str = include_str!("../data/physics.toml");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TuningFile {
    powder_snow: PowderSnowTuning,
    piston: PistonNames,
    clip: ClipNames,
    fluids: FluidNames,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FluidNames {
    water: String,
    lava: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PowderSnowTuning {
    falling_distance: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PistonNames {
    bases: Vec<String>,
    head: String,
    moving: String,
    short_progress: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipNames {
    fall_damage_resetting: String,
    end_portals: Vec<String>,
    nether_portal: String,
}

pub struct Tuning {
    pub powder_snow_falling_distance: f64,
    pub piston_bases: Vec<Block>,
    pub piston_head: Block,
    pub moving_piston: Block,
    pub short_progress: f32,
    pub fall_damage_resetting: String,
    pub end_portals: Vec<Block>,
    pub nether_portal: Block,
    pub water: String,
    pub lava: String,
}

fn block(name: &str) -> Block {
    Block::from_name(name)
        .unwrap_or_else(|| panic!("data/physics.toml names {name}, which is not a block"))
}

pub fn tuning() -> &'static Tuning {
    static TUNING: OnceLock<Tuning> = OnceLock::new();
    TUNING.get_or_init(|| {
        let file: TuningFile = toml::from_str(FILE)
            .unwrap_or_else(|error| panic!("data/physics.toml is invalid: {error}"));
        Tuning {
            powder_snow_falling_distance: file.powder_snow.falling_distance,
            piston_bases: file.piston.bases.iter().map(|name| block(name)).collect(),
            piston_head: block(&file.piston.head),
            moving_piston: block(&file.piston.moving),
            short_progress: file.piston.short_progress,
            fall_damage_resetting: file.clip.fall_damage_resetting,
            end_portals: file
                .clip
                .end_portals
                .iter()
                .map(|name| block(name))
                .collect(),
            nether_portal: block(&file.clip.nether_portal),
            water: file.fluids.water,
            lava: file.fluids.lava,
        }
    })
}
