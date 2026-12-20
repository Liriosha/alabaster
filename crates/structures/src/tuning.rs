use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};

use crate::definition::TemplateId;
use calcite_worldgen::template::template_id;

const LEGACY: &str = include_str!("../data/legacy.toml");

#[derive(Clone, Copy, Debug)]
pub struct Template(pub TemplateId);

impl<'de> Deserialize<'de> for Template {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Template, D::Error> {
        let name = String::deserialize(deserializer)?;
        Ok(Template(template_id(&name)))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placed {
    pub template: Template,
    pub pivot: [i32; 3],
    pub offset: [i32; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Igloo {
    pub start_y: i32,
    pub basement_chance: f64,
    pub min_depth: i32,
    pub depth_range: i32,
    pub top: Placed,
    pub ladder: Placed,
    pub laboratory: Placed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shipwreck {
    pub start_y: i32,
    pub pivot: [i32; 3],
    pub max_region_size: i32,
    pub beached_sink_range: i32,
    pub beached: Vec<Template>,
    pub ocean: Vec<Template>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OceanRuin {
    pub start_y: i32,
    pub large_integrity: f32,
    pub small_integrity: f32,
    pub cracked_integrity: f32,
    pub mossy_integrity: f32,
    pub large_corner: [i32; 3],
    pub small_corner: [i32; 3],
    pub cluster_min: i32,
    pub cluster_max: i32,
    pub warm: Vec<Template>,
    pub big_warm: Vec<Template>,
    pub brick: Vec<Template>,
    pub cracked: Vec<Template>,
    pub mossy: Vec<Template>,
    pub big_brick: Vec<Template>,
    pub big_cracked: Vec<Template>,
    pub big_mossy: Vec<Template>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetherFossil {
    pub templates: Vec<Template>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuinedPortal {
    pub giant_chance: f32,
    pub front_back_mirror_chance: f32,
    pub min_y_above_bottom: i32,
    pub mountain_min_y: i32,
    pub nether_air_pocket_y: [i32; 2],
    pub nether_lava_level_y: [i32; 2],
    pub nether_open_y: [i32; 2],
    pub nether_lava_level_chance: f32,
    pub partly_buried_rise: [i32; 2],
    pub corners_on_ground: i32,
    pub snow_temperature: f32,
    pub portals: Vec<Template>,
    pub giant_portals: Vec<Template>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum FortressPiece {
    BridgeStraight,
    BridgeCrossing,
    RoomCrossing,
    StairsRoom,
    MonsterThrone,
    CastleEntrance,
    SmallCorridor,
    SmallCorridorCrossing,
    SmallCorridorRightTurn,
    SmallCorridorLeftTurn,
    CorridorStairs,
    CorridorTBalcony,
    StalkRoom,
    BridgeEndFiller,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct PieceWeight<P> {
    pub piece: P,
    pub weight: i32,
    pub max: i32,
    pub allow_in_row: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fortress {
    pub start_y: i32,
    pub max_depth: i32,
    pub max_distance: i32,
    pub lowest_y: i32,
    pub heights: [i32; 2],
    pub attempts: i32,
    pub bridge: Vec<PieceWeight<FortressPiece>>,
    pub castle: Vec<PieceWeight<FortressPiece>>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum StrongholdPiece {
    Straight,
    PrisonHall,
    LeftTurn,
    RightTurn,
    RoomCrossing,
    StraightStairsDown,
    StairsDown,
    FiveCrossing,
    ChestCorridor,
    Library,
    PortalRoom,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct StrongholdWeight {
    pub piece: StrongholdPiece,
    pub weight: i32,
    pub max: i32,
    #[serde(default)]
    pub deeper_than: Option<i32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stronghold {
    pub start_y: i32,
    pub max_depth: i32,
    pub max_distance: i32,
    pub lowest_y: i32,
    pub attempts: i32,
    pub below_sea_level: i32,
    pub pieces: Vec<StrongholdWeight>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Numbered {
    pub prefix: String,
    pub count: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MansionFloor {
    pub carpet_south: String,
    pub carpet_west: String,
    pub indoors_wall: String,
    pub indoors_door: String,
    pub room_1x1: Numbered,
    pub room_1x1_secret: Numbered,
    pub room_1x2_side: Numbered,
    pub room_1x2_front: Numbered,
    pub room_1x2_secret: Numbered,
    pub room_2x2: Numbered,
    pub room_2x2_secret: String,
    #[serde(default)]
    pub stairs_side: Option<String>,
    #[serde(default)]
    pub stairs_front: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mansion {
    pub floors: [MansionFloor; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Legacy {
    pub igloo: Igloo,
    pub shipwreck: Shipwreck,
    pub ocean_ruin: OceanRuin,
    pub nether_fossil: NetherFossil,
    pub ruined_portal: RuinedPortal,
    pub fortress: Fortress,
    pub stronghold: Stronghold,
    pub mansion: Mansion,
}

pub fn legacy() -> &'static Legacy {
    static LOADED: OnceLock<Legacy> = OnceLock::new();
    LOADED.get_or_init(|| {
        toml::from_str(LEGACY)
            .unwrap_or_else(|error| panic!("data/legacy.toml is invalid: {error}"))
    })
}
