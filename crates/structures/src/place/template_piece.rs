use crate::definition::TemplateId;
use crate::geometry::{BoundingBox, offset, template_box, transform};
use crate::place::Placing;
use calcite_worldgen::template::TemplateLevel;
use calcite_worldgen::template::{PlaceSettings, place_in_world, random_palette, template};

const UPDATE_CLIENTS: u32 = 2;
const UPDATE_ALL: u32 = 3;

pub type Markers<'m, L> = dyn for<'a, 'w> FnMut(&str, [i32; 3], &'a mut Placing<'w, L>) + 'm;

pub fn post_process<L: TemplateLevel>(
    id: TemplateId,
    position: [i32; 3],
    bb: &mut BoundingBox,
    settings: &PlaceSettings,
    placing: &mut Placing<L>,
    markers: &mut Markers<'_, L>,
) {
    let data = template(id);
    *bb = template_box(
        position,
        settings.rotation,
        settings.pivot,
        settings.mirror,
        data.size,
    );
    let reference = placing.reference;
    if !place_in_world(
        id,
        position,
        reference,
        settings,
        &mut placing.target(),
        UPDATE_CLIENTS,
    ) {
        return;
    }
    let palette = random_palette(data.palette_count(), position);
    let located = |pos| {
        offset(
            transform(pos, settings.mirror, settings.rotation, settings.pivot),
            position,
        )
    };
    for info in data
        .blocks(palette)
        .filter(|info| info.state.block() == calcite_worldgen::block!("minecraft:structure_block"))
    {
        let pos = located(info.pos);
        let Some(tag) = info
            .tag
            .map(|index| data.tag(index))
            .filter(|_| settings.is_inside(pos))
        else {
            continue;
        };
        if tag.string("mode") == Some("DATA") {
            markers(tag.string("metadata").unwrap_or(""), pos, placing);
        }
    }
    for info in data
        .blocks(palette)
        .filter(|info| info.state.block() == calcite_worldgen::block!("minecraft:jigsaw"))
    {
        let pos = located(info.pos);
        if let Some(index) = info.tag.filter(|_| settings.is_inside(pos)) {
            let state = data
                .final_state(index)
                .unwrap_or(calcite_data::BlockState::AIR);
            placing.set_block(pos, state, UPDATE_ALL);
        }
    }
}
