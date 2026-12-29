use std::sync::OnceLock;

use crate::biome::{Biome, biome_names};
use crate::feature::defs::{
    FeatureDef, FeatureId, PlacedId, biome_features, bone_meal_tag, feature_names, features,
};

pub fn named_feature(name: &str) -> Option<FeatureId> {
    feature_names()
        .iter()
        .position(|feature| *feature == name)
        .map(|index| index as FeatureId)
}

pub fn huge_mushroom_radius(feature: FeatureId) -> Option<i32> {
    match &features()[usize::from(feature)] {
        FeatureDef::HugeMushroom(def) => Some(def.radius),
        _ => None,
    }
}

pub fn bone_meal_features(biome: Biome) -> &'static [FeatureId] {
    static BY_BIOME: OnceLock<Vec<OnceLock<Vec<FeatureId>>>> = OnceLock::new();
    BY_BIOME.get_or_init(|| biome_names().iter().map(|_| OnceLock::new()).collect())
        [usize::from(biome)]
    .get_or_init(|| spawnable(biome))
}

fn spawnable(biome: Biome) -> Vec<FeatureId> {
    let mut features = Vec::new();
    for step in biome_features(biome).steps {
        for &placed in step.members().iter() {
            placed_features(placed, &mut features);
        }
    }
    let tagged = bone_meal_tag();
    features.retain(|feature| tagged.contains(feature));
    features
}

fn placed_features(placed: PlacedId, out: &mut Vec<FeatureId>) {
    let feature = crate::feature::defs::placed()[usize::from(placed)].feature;
    out.push(feature);
    match &features()[usize::from(feature)] {
        FeatureDef::RandomSelector { features, default } => {
            for &(placed, _) in features.iter() {
                placed_features(placed, out);
            }
            placed_features(*default, out);
        }
        FeatureDef::WeightedSelector(list) => {
            for &(placed, _) in list.entries.iter() {
                placed_features(placed, out);
            }
        }
        FeatureDef::SimpleSelector(features)
        | FeatureDef::Overlay(features)
        | FeatureDef::Sequence(features) => {
            for &placed in features.members().iter() {
                placed_features(placed, out);
            }
        }
        FeatureDef::BooleanSelector(when_true, when_false) => {
            placed_features(*when_true, out);
            placed_features(*when_false, out);
        }
        _ => {}
    }
}
