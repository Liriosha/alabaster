use calcite_codec::{self as codec, DataResult, Either, Fields, either};
use calcite_nbt::{Compound, Tag};

use super::decompose::{Quaternion, decompose, from_axis_angle, normalized};
use crate::game::entities::load_codecs::fixed;

pub struct Transformation {
    pub translation: [f32; 3],
    pub left_rotation: Quaternion,
    pub scale: [f32; 3],
    pub right_rotation: Quaternion,
}

impl Transformation {
    pub const IDENTITY: Transformation = Transformation {
        translation: [0.0; 3],
        left_rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        right_rotation: [0.0, 0.0, 0.0, 1.0],
    };
}

fn floats<const N: usize>(tag: &Tag) -> DataResult<'_, [f32; N]> {
    codec::list(tag, codec::float).flat_map(fixed)
}

fn axis_angle(tag: &Tag) -> DataResult<'_, Quaternion> {
    codec::map(tag).flat_map(|map| {
        let mut fields = Fields::new();
        let angle = fields.take(codec::field(map, "angle", codec::float));
        let axis = fields.take(codec::field(map, "axis", floats::<3>));
        fields.finish(|| Some(from_axis_angle(angle?, axis?)))
    })
}

fn quaternion(tag: &Tag) -> DataResult<'_, Quaternion> {
    either(floats::<4>(tag).map(normalized), || axis_angle(tag)).map(Either::unwrap)
}

fn parts(tag: &Tag) -> DataResult<'_, Transformation> {
    codec::map(tag).flat_map(|map| {
        let mut fields = Fields::new();
        let translation = fields.take(codec::field(map, "translation", floats::<3>));
        let left_rotation = fields.take(codec::field(map, "left_rotation", quaternion));
        let scale = fields.take(codec::field(map, "scale", floats::<3>));
        let right_rotation = fields.take(codec::field(map, "right_rotation", quaternion));
        fields.finish(|| {
            Some(Transformation {
                translation: translation?,
                left_rotation: left_rotation?,
                scale: scale?,
                right_rotation: right_rotation?,
            })
        })
    })
}

fn matrix(tag: &Tag) -> DataResult<'_, Transformation> {
    floats::<16>(tag).map(|rows| {
        let found = decompose(&rows);
        Transformation {
            translation: found.translation,
            left_rotation: found.left_rotation,
            scale: found.scale,
            right_rotation: found.right_rotation,
        }
    })
}

pub fn reloaded(transformation: &Transformation) -> Transformation {
    let saved = |value: f32| if value == 0.0 { 0.0 } else { value };
    Transformation {
        translation: transformation.translation.map(saved),
        left_rotation: normalized(transformation.left_rotation.map(saved)),
        scale: transformation.scale.map(saved),
        right_rotation: normalized(transformation.right_rotation.map(saved)),
    }
}

pub fn decode(tag: &Tag) -> DataResult<'_, Transformation> {
    either(parts(tag), || matrix(tag)).map(Either::unwrap)
}

fn float_list(values: &[f32]) -> Tag {
    Tag::List(values.iter().map(|&value| Tag::from_float(value)).collect())
}

pub fn encode(transformation: &Transformation) -> Tag {
    let mut tag = Compound::new();
    tag.insert(
        "translation".to_owned(),
        float_list(&transformation.translation),
    );
    tag.insert(
        "left_rotation".to_owned(),
        float_list(&transformation.left_rotation),
    );
    tag.insert("scale".to_owned(), float_list(&transformation.scale));
    tag.insert(
        "right_rotation".to_owned(),
        float_list(&transformation.right_rotation),
    );
    Tag::Compound(tag)
}
