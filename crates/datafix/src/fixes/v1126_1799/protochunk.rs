use calcite_nbt::Tag;

use super::palette::byte_buffer;
use crate::fix::Cx;
use crate::layout::Ty;
use crate::read::reread;
use crate::tag::{
    boolean, get, get_mut, is_number, number_bool, number_int, remove, set, stream, string,
};

fn status(level: &Tag) -> &'static str {
    let terrain = number_bool(get(level, "TerrainPopulated"), false);
    let light = !get(level, "LightPopulated").is_some_and(is_number)
        || number_bool(get(level, "LightPopulated"), false);
    match (terrain, light) {
        (true, true) => "mobs_spawned",
        (true, false) => "decorated",
        (false, _) => "carved",
    }
}

fn repack_biomes(level: &mut Tag) {
    if let Some(buffer) = byte_buffer(get(level, "Biomes")) {
        let biomes = (0..256)
            .map(|i| buffer.get(i).map_or(0, |&biome| i32::from(biome) & 255))
            .collect();
        set(level, "Biomes", Tag::IntArray(biomes));
    }
}

fn repack_ticks(level: &mut Tag) {
    let Some(ticks) = get(level, "TileTicks").and_then(stream) else {
        return;
    };
    let mut sections: Vec<Vec<Tag>> = vec![Vec::new(); 16];
    for tick in &ticks {
        let x = number_int(get(tick, "x"), 0);
        let y = number_int(get(tick, "y"), 0);
        let z = number_int(get(tick, "z"), 0);
        let packed = (x & 15 | (y & 15) << 4 | (z & 15) << 8) as i16;
        if let Some(section) = usize::try_from(y >> 4)
            .ok()
            .and_then(|index| sections.get_mut(index))
        {
            section.push(Tag::Short(packed));
        }
    }
    remove(level, "TileTicks");
    set(
        level,
        "ToBeTicked",
        Tag::List(sections.into_iter().map(Tag::List).collect()),
    );
}

pub fn proto_chunks(cx: &mut Cx) {
    let output = cx.output();
    cx.each(Ty::Chunk, |chunk| {
        if let Some(level) = get_mut(chunk, "Level") {
            let status = status(level);
            repack_biomes(level);
            repack_ticks(level);
            set(level, "Status", string(status));
            set(level, "hasLegacyStructureData", boolean(true));
        }
        reread(output, Ty::Chunk, chunk);
    });
}

pub fn heightmaps(cx: &mut Cx) {
    cx.each(Ty::Chunk, |chunk| {
        let Some(Tag::Compound(heightmaps)) =
            get_mut(chunk, "Level").and_then(|level| get_mut(level, "Heightmaps"))
        else {
            return;
        };
        let renames: [(&str, &[&str]); 4] = [
            ("LIQUID", &["WORLD_SURFACE_WG"]),
            ("SOLID", &["OCEAN_FLOOR_WG", "OCEAN_FLOOR"]),
            ("LIGHT", &["LIGHT_BLOCKING"]),
            ("RAIN", &["MOTION_BLOCKING", "MOTION_BLOCKING_NO_LEAVES"]),
        ];
        for (old, new) in renames {
            if let Some(value) = heightmaps.remove(old) {
                for key in new {
                    heightmaps.insert((*key).to_owned(), value.clone());
                }
            }
        }
    });
}
