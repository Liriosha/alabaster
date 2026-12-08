use std::collections::BTreeMap;
use std::sync::OnceLock;

use calcite_data::Block;
use serde::de::Error;
use serde::{Deserialize, Deserializer};

const PLACEMENT: &str = include_str!("../../data/placement.toml");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownBlock(pub Block);

impl<'de> Deserialize<'de> for KnownBlock {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<KnownBlock, D::Error> {
        let name = String::deserialize(deserializer)?;
        Block::from_name(&name)
            .map(KnownBlock)
            .ok_or_else(|| D::Error::custom(format!("{name} is not a block")))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loot {
    pub buried_treasure: String,
    pub desert_pyramid: String,
    pub desert_pyramid_archaeology: String,
    pub jungle_temple: String,
    pub jungle_temple_dispenser: String,
    pub stronghold_corridor: String,
    pub stronghold_crossing: String,
    pub stronghold_library: String,
    pub nether_bridge: String,
    pub abandoned_mineshaft: String,
    pub igloo: String,
    pub end_city: String,
    pub woodland_mansion: String,
    pub shipwreck: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Archaeology {
    pub candidate: KnownBlock,
    pub replacement: KnownBlock,
    pub loot_table: String,
    pub limit: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OceanRuin {
    pub big_chest: String,
    pub small_chest: String,
    pub warm_archaeology: Archaeology,
    pub cold_archaeology: Archaeology,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drowned {
    pub baby_chance: f32,
    pub jockey_chance: f64,
    pub armed_chance: f64,
    pub weapons: i32,
    pub tridents: i32,
    pub mount_chance: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuinedPortal {
    pub gold_to_air: f32,
    pub lava_to_magma: f32,
    pub netherrack_to_magma: f32,
    pub netherrack_by_distance: Vec<f32>,
    pub max_y_difference: i32,
    pub drip_length: i32,
    pub drip_chance: f32,
    pub leaves_chance: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mansion {
    pub mage: String,
    pub warrior: String,
    pub allay: String,
    pub allay_groups: i32,
    pub armed: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    steps: Vec<String>,
    shape_check_blocks: Vec<KnownBlock>,
    replaceable_by_structures: Vec<KnownBlock>,
    loot: Loot,
    ocean_ruin: OceanRuin,
    ruined_portal: RuinedPortal,
    drowned: Drowned,
    mansion: Mansion,
}

pub struct Placement {
    pub steps: Vec<String>,
    pub shape_check_blocks: Vec<Block>,
    pub replaceable_by_structures: Vec<Block>,
    pub loot: Loot,
    pub ocean_ruin: OceanRuin,
    pub ruined_portal: RuinedPortal,
    pub drowned: Drowned,
    pub mansion: Mansion,
}

pub fn placement() -> &'static Placement {
    static PARSED: OnceLock<Placement> = OnceLock::new();
    PARSED.get_or_init(|| {
        let raw: Raw = toml::from_str(PLACEMENT)
            .unwrap_or_else(|error| panic!("data/placement.toml is invalid: {error}"));
        Placement {
            steps: raw.steps,
            shape_check_blocks: raw
                .shape_check_blocks
                .into_iter()
                .map(|known| known.0)
                .collect(),
            replaceable_by_structures: raw
                .replaceable_by_structures
                .into_iter()
                .map(|known| known.0)
                .collect(),
            loot: raw.loot,
            ocean_ruin: raw.ocean_ruin,
            ruined_portal: raw.ruined_portal,
            drowned: raw.drowned,
            mansion: raw.mansion,
        }
    })
}

pub fn step_index(step: &str) -> usize {
    placement()
        .steps
        .iter()
        .position(|name| name == step)
        .unwrap_or_else(|| panic!("{step} is not a decoration step"))
}
