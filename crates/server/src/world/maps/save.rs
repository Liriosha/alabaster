use calcite_codec::{
    DataResult, Fields, as_number, boolean, field, fixed_ints, int, list, map, not_a_list, number,
    optional_field, string,
};
use calcite_data::{dye_by_name, dye_name, identifier};
use calcite_nbt::{Compound, Tag};
use calcite_protocol::Component;

use super::banners::MapBanner;
use super::data::{MAX_SCALE, MapData};
use super::frames::MapFrame;

const PIXELS: usize = 16384;
const WHITE: &str = "white";

fn bytes(tag: &Tag) -> DataResult<'_, Vec<i8>> {
    match tag {
        Tag::ByteArray(values) => DataResult::Success(values.clone()),
        Tag::IntArray(values) => {
            DataResult::Success(values.iter().map(|value| *value as i8).collect())
        }
        Tag::LongArray(values) => {
            DataResult::Success(values.iter().map(|value| *value as i8).collect())
        }
        Tag::List(values) => match values
            .iter()
            .map(|value| as_number(value).map(|number| number.int_value() as i8))
            .collect()
        {
            Some(bytes) => DataResult::Success(bytes),
            None => DataResult::error(move || format!("Some elements are not bytes: {tag}")),
        },
        other => not_a_list(other),
    }
}

fn byte(tag: &Tag) -> DataResult<'_, i8> {
    number(tag).map(|number| number.int_value() as i8)
}

fn dimension(tag: &Tag) -> DataResult<'_, String> {
    string(tag).flat_map(|text| match identifier::read(&text) {
        Ok(name) => DataResult::Success(name),
        Err(message) => {
            DataResult::error(move || format!("Not a valid resource location: {text} {message}"))
        }
    })
}

fn read_banner(tag: &Tag) -> DataResult<'_, MapBanner> {
    map(tag).flat_map(|banner| {
        let dye = banner
            .string("color")
            .and_then(dye_by_name)
            .or_else(|| dye_by_name(WHITE))
            .expect("white is a dye");
        let name = banner.get("name").map(|name| Component::Tag(name.clone()));
        field(banner, "pos", fixed_ints::<3>).map(|pos| MapBanner { pos, dye, name })
    })
}

fn read_frame(tag: &Tag) -> DataResult<'_, MapFrame> {
    map(tag).flat_map(|frame| {
        let mut fields = Fields::new();
        let pos = fields.take(field(frame, "pos", fixed_ints::<3>));
        let rotation = fields.take(field(frame, "rotation", int));
        let entity_id = fields.take(field(frame, "entity_id", int));
        fields.finish(|| {
            Some(MapFrame {
                pos: pos?,
                rotation: rotation?,
                entity_id: entity_id?,
            })
        })
    })
}

pub fn load_map(tag: &Compound) -> DataResult<'_, MapData> {
    let mut fields = Fields::new();
    let dimension = fields.take(field(tag, "dimension", dimension));
    let center_x = fields.take(field(tag, "xCenter", int));
    let center_z = fields.take(field(tag, "zCenter", int));
    let scale = fields.take(optional_field(tag, "scale", byte));
    let colors = fields.take(field(tag, "colors", bytes));
    let tracking_position = fields.take(optional_field(tag, "trackingPosition", boolean));
    let unlimited_tracking = fields.take(optional_field(tag, "unlimitedTracking", boolean));
    let locked = fields.take(optional_field(tag, "locked", boolean));
    let banners = fields.take(optional_field(tag, "banners", |banners| {
        list(banners, read_banner)
    }));
    let frames = fields.take(optional_field(tag, "frames", |frames| {
        list(frames, read_frame)
    }));
    fields.finish(|| {
        let scale = scale?.unwrap_or(0).clamp(0, MAX_SCALE);
        let tracking = [
            tracking_position?.unwrap_or(true),
            unlimited_tracking?.unwrap_or(false),
        ];
        let mut map = MapData::new(
            [center_x?, center_z?],
            scale,
            tracking,
            locked?.unwrap_or(false),
            &dimension?,
        );
        let colors = colors?;
        if colors.len() == PIXELS {
            for (pixel, color) in map.colors.iter_mut().zip(colors) {
                *pixel = color as u8;
            }
        }
        for banner in banners?.unwrap_or_default() {
            map.load_banner(banner);
        }
        for frame in frames?.unwrap_or_default() {
            map.load_frame(frame);
        }
        Some(map)
    })
}

fn write_banner(banner: &MapBanner) -> Tag {
    let mut tag = Compound::new();
    tag.insert("pos".to_owned(), Tag::IntArray(banner.pos.to_vec()));
    if let Some(color) = dye_name(banner.dye).filter(|color| *color != WHITE) {
        tag.insert("color".to_owned(), Tag::String(color.to_owned()));
    }
    if let Some(name) = &banner.name {
        tag.insert("name".to_owned(), name.to_nbt());
    }
    Tag::Compound(tag)
}

fn write_frame(frame: &MapFrame) -> Tag {
    let mut tag = Compound::new();
    tag.insert("pos".to_owned(), Tag::IntArray(frame.pos.to_vec()));
    tag.insert("rotation".to_owned(), Tag::Int(frame.rotation));
    tag.insert("entity_id".to_owned(), Tag::Int(frame.entity_id));
    Tag::Compound(tag)
}

pub fn save_map(map: &MapData) -> Compound {
    let mut tag = Compound::new();
    tag.insert("dimension".to_owned(), Tag::String(map.dimension.clone()));
    tag.insert("xCenter".to_owned(), Tag::Int(map.center_x));
    tag.insert("zCenter".to_owned(), Tag::Int(map.center_z));
    if map.scale != 0 {
        tag.insert("scale".to_owned(), Tag::Byte(map.scale));
    }
    tag.insert(
        "colors".to_owned(),
        Tag::ByteArray(map.colors.iter().map(|&color| color as i8).collect()),
    );
    if !map.tracking_position {
        tag.insert("trackingPosition".to_owned(), Tag::Byte(0));
    }
    if map.unlimited_tracking {
        tag.insert("unlimitedTracking".to_owned(), Tag::Byte(1));
    }
    if map.locked {
        tag.insert("locked".to_owned(), Tag::Byte(1));
    }
    if map.banners.iter().next().is_some() {
        tag.insert(
            "banners".to_owned(),
            Tag::List(map.banners.values().map(write_banner).collect()),
        );
    }
    if map.frames.iter().next().is_some() {
        tag.insert(
            "frames".to_owned(),
            Tag::List(map.frames.values().map(write_frame).collect()),
        );
    }
    tag
}
