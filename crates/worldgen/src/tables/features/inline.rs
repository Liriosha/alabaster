use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use calcite_registries::value::Value;

use crate::feature::defs::{
    FeatureDef, FeatureId, PlacedDef, feature_names, features, placed, placed_names,
};
use crate::tables::features::{Features, Providers};
use crate::tables::leak;
use crate::tables::processors::Processors;
use crate::tables::tables;
use crate::template::processor::Processor;

struct Inline {
    known: Vec<(Value, FeatureId)>,
    features: Vec<&'static FeatureDef>,
    placed: Vec<&'static PlacedDef>,
    processors: Vec<&'static [Processor]>,
}

static INLINE: Mutex<Inline> = Mutex::new(Inline {
    known: Vec::new(),
    features: Vec::new(),
    placed: Vec::new(),
    processors: Vec::new(),
});

fn inline() -> MutexGuard<'static, Inline> {
    INLINE
        .lock()
        .expect("no thread panics while it holds the inline features")
}

fn ids(names: &'static [&'static str]) -> HashMap<&'static str, u16> {
    names
        .iter()
        .enumerate()
        .map(|(index, name)| (*name, index as u16))
        .collect()
}

fn fits(count: usize) -> bool {
    count <= usize::from(u16::MAX) + 1
}

fn converted<T>(
    inline: &mut Inline,
    convert: impl FnOnce(&mut Features) -> T,
) -> Option<(T, usize)> {
    let first_feature = features().len() + inline.features.len();
    let first_placed = placed().len() + inline.placed.len();
    let first_list = tables().processors.len() + inline.processors.len();
    let mut processors = Processors::installed(first_list);
    let mut builder = Features {
        providers: Providers::installed(),
        processors: &mut processors,
        feature_ids: ids(feature_names()),
        placed_ids: ids(placed_names()),
        features: (0..first_feature).map(|_| None).collect(),
        placed: (0..first_placed).map(|_| None).collect(),
    };
    let result = convert(&mut builder);
    let Features {
        features, placed, ..
    } = builder;
    if !fits(features.len()) || !fits(placed.len()) || !fits(processors.lists.len()) {
        return None;
    }
    let count = features.len();
    inline.features.extend(
        features
            .into_iter()
            .skip(first_feature)
            .map(|feature| leak::value(feature.expect("every inline feature is converted"))),
    );
    inline.placed.extend(
        placed
            .into_iter()
            .skip(first_placed)
            .map(|placed| leak::value(placed.expect("every inline placed feature is converted"))),
    );
    inline.processors.extend(
        processors
            .lists
            .into_iter()
            .skip(first_list)
            .map(leak::slice),
    );
    Some((result, count))
}

pub fn inline_feature(value: &Value) -> Option<FeatureId> {
    let mut inline = inline();
    if let Some((_, id)) = inline.known.iter().find(|(known, _)| known == value) {
        return Some(*id);
    }
    let (_, count) = converted(&mut inline, |builder| {
        let top = builder.feature_body(value);
        builder.features.push(Some(top));
    })?;
    let id = (count - 1) as FeatureId;
    inline.known.push((value.clone(), id));
    Some(id)
}

pub fn inline_converted<T>(convert: impl FnOnce(&mut Features) -> T) -> Option<T> {
    converted(&mut inline(), convert).map(|(result, _)| result)
}

pub fn inline_feature_def(index: usize) -> &'static FeatureDef {
    inline().features[index]
}

pub fn inline_placed_def(index: usize) -> &'static PlacedDef {
    inline().placed[index]
}

pub fn inline_processor_list(index: usize) -> &'static [Processor] {
    inline().processors[index]
}
