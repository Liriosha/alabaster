use crate::definition::{PortalPlacement, Projection};
use crate::geometry::{Mirror, Rotation};
use crate::legacy::stronghold::SmallDoor;

pub const ROTATIONS: [(Rotation, &str); 4] = [
    (Rotation::None, "NONE"),
    (Rotation::Clockwise90, "CLOCKWISE_90"),
    (Rotation::Clockwise180, "CLOCKWISE_180"),
    (Rotation::CounterClockwise90, "COUNTERCLOCKWISE_90"),
];
pub const MIRRORS: [(Mirror, &str); 3] = [
    (Mirror::None, "NONE"),
    (Mirror::LeftRight, "LEFT_RIGHT"),
    (Mirror::FrontBack, "FRONT_BACK"),
];
pub const DOORS: [(SmallDoor, &str); 4] = [
    (SmallDoor::Opening, "OPENING"),
    (SmallDoor::WoodDoor, "WOOD_DOOR"),
    (SmallDoor::Grates, "GRATES"),
    (SmallDoor::IronDoor, "IRON_DOOR"),
];
pub const PROJECTIONS: [(Projection, &str); 2] = [
    (Projection::Rigid, "rigid"),
    (Projection::TerrainMatching, "terrain_matching"),
];
pub const VERTICAL_PLACEMENTS: [(PortalPlacement, &str); 6] = [
    (PortalPlacement::OnLandSurface, "on_land_surface"),
    (PortalPlacement::PartlyBuried, "partly_buried"),
    (PortalPlacement::OnOceanFloor, "on_ocean_floor"),
    (PortalPlacement::InMountain, "in_mountain"),
    (PortalPlacement::Underground, "underground"),
    (PortalPlacement::InNether, "in_nether"),
];
pub const OCEAN_RUIN_TYPES: [(bool, &str); 2] = [(true, "WARM"), (false, "COLD")];
pub const LIQUID_SETTINGS: [(bool, &str); 2] =
    [(true, "apply_waterlogging"), (false, "ignore_waterlogging")];

pub fn name_of<T: PartialEq + Copy>(table: &[(T, &'static str)], value: T) -> &'static str {
    table
        .iter()
        .find(|(each, _)| *each == value)
        .map(|(_, name)| *name)
        .expect("every value has a saved name")
}

pub fn value_of<T: Copy>(table: &[(T, &str)], name: &str) -> Option<T> {
    table
        .iter()
        .find(|(_, each)| *each == name)
        .map(|(value, _)| *value)
}
