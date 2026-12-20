use calcite_items::{ItemStack, Value};

use super::assemble::with_template;
use super::{Grid, MapScales, test};
use crate::world::maps::map_id;

const MAP_POST_PROCESSING: &str = "minecraft:map_post_processing";
const SCALE: u16 = 1;
const MAX_SCALE: i8 = 4;
const SIDE: usize = 3;
const CENTER: usize = 4;

pub struct Extending<'a> {
    pub map: &'a [u32],
    pub material: &'a [u32],
    pub item: Option<u32>,
    pub count: i32,
    pub patch: &'a [u8],
}

fn pattern_matches(extending: &Extending, grid: &Grid) -> bool {
    grid.width == SIDE
        && grid.height == SIDE
        && grid.items.iter().enumerate().all(|(index, stack)| {
            let ingredient = if index == CENTER {
                extending.map
            } else {
                extending.material
            };
            stack.is_some_and(|stack| test(ingredient, stack))
        })
}

fn filled_map<'a>(grid: &Grid<'a>) -> Option<&'a ItemStack> {
    grid.items
        .iter()
        .flatten()
        .copied()
        .find(|stack| map_id(stack).is_some())
}

pub(super) fn extending_matches(
    extending: &Extending,
    grid: &Grid,
    maps: &mut dyn MapScales,
) -> bool {
    pattern_matches(extending, grid)
        && filled_map(grid)
            .and_then(map_id)
            .and_then(|id| maps.map_scale(id))
            .is_some_and(|scale| scale < MAX_SCALE)
}

pub(super) fn extended(extending: &Extending, grid: &Grid) -> Option<ItemStack> {
    let source = filled_map(grid)?;
    let mut map = with_template(
        source,
        extending.item.unwrap_or(source.item),
        extending.count,
        0,
        extending.patch,
    )?;
    map.set_component(MAP_POST_PROCESSING, Value::Enum(SCALE));
    Some(map)
}
