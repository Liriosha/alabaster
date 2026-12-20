use std::borrow::Cow;
use std::collections::{BTreeSet, HashSet};

use calcite_data::BlockState;
use calcite_random::XoroshiroRandom;

use crate::biome::{Biome, BiomeSource};
use crate::feature::defs::{PlacedId, biome_features, placed_names};
use crate::feature::level::FeatureLevel;
use crate::feature::placement::{biome_has_feature, place};
use crate::feature::random::WorldgenRandom;
use crate::feature::region::Region;
use crate::feature::sorter::FeatureOrder;
use crate::flat::FlatTerrain;
use crate::tags::IdSet;

const DECORATION_STEPS: usize = 11;
const LAKES: usize = 1;
const UNDERGROUND_STRUCTURES: usize = 3;
const SURFACE_STRUCTURES: usize = 4;
const TOP_LAYER_MODIFICATION: usize = 10;
const FLAT_LAKES: [&str; 2] = [
    "minecraft:lake_lava_underground",
    "minecraft:lake_lava_surface",
];
const UPDATE_CLIENTS: u32 = 2;
const BIOME_DECORATION: &str = "Biome decoration";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepFeature {
    Placed(PlacedId),
    FillLayer { height: usize, state: BlockState },
}

struct Adjusted {
    biome: Biome,
    features: HashSet<PlacedId>,
}

pub struct Decorator {
    order: FeatureOrder<StepFeature>,
    settings: Vec<(Biome, Vec<Vec<StepFeature>>)>,
    adjusted: Option<Adjusted>,
}

impl Decorator {
    pub fn new(source: &BiomeSource) -> Decorator {
        let settings = source
            .possible_biomes()
            .into_iter()
            .map(|biome| (biome, biome_steps(biome)))
            .collect();
        Decorator::from_settings(settings, None)
    }

    pub fn flat(terrain: &FlatTerrain) -> Decorator {
        let biome = terrain.biome();
        let mut steps: Vec<Vec<StepFeature>> = Vec::new();
        let mut add = |step: usize, feature: StepFeature| {
            if steps.len() <= step {
                steps.resize_with(step + 1, Vec::new);
            }
            steps[step].push(feature);
        };
        if terrain.lakes() {
            for lake in FLAT_LAKES {
                let placed =
                    placed_feature(lake).unwrap_or_else(|| panic!("{lake} is a placed feature"));
                add(LAKES, StepFeature::Placed(placed));
            }
        }
        if terrain.decorates() {
            for (step, features) in biome_steps(biome).into_iter().enumerate() {
                let skipped = step == UNDERGROUND_STRUCTURES
                    || step == SURFACE_STRUCTURES
                    || terrain.lakes() && step == LAKES;
                for feature in features.into_iter().filter(|_| !skipped) {
                    add(step, feature);
                }
            }
        }
        for (height, state) in terrain.fill_layers() {
            add(
                TOP_LAYER_MODIFICATION,
                StepFeature::FillLayer { height, state },
            );
        }
        let features = steps
            .iter()
            .flatten()
            .filter_map(|feature| match feature {
                StepFeature::Placed(placed) => Some(*placed),
                StepFeature::FillLayer { .. } => None,
            })
            .collect();
        Decorator::from_settings(vec![(biome, steps)], Some(Adjusted { biome, features }))
    }

    fn from_settings(
        settings: Vec<(Biome, Vec<Vec<StepFeature>>)>,
        adjusted: Option<Adjusted>,
    ) -> Decorator {
        let lists: Vec<Vec<Vec<StepFeature>>> =
            settings.iter().map(|(_, steps)| steps.clone()).collect();
        Decorator {
            order: FeatureOrder::new(&lists),
            settings,
            adjusted,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.order.steps().iter().all(Vec::is_empty)
    }

    fn has_feature(&self, biome: Biome, placed: PlacedId) -> bool {
        match &self.adjusted {
            Some(adjusted) if adjusted.biome == biome => adjusted.features.contains(&placed),
            _ => biome_has_feature(biome, placed),
        }
    }

    pub fn decorate(&self, region: &mut Region) {
        self.decorate_with_structures(region, &mut |_, _, _, _| {});
    }

    pub fn decorate_with_structures(
        &self,
        region: &mut Region,
        structures: &mut dyn FnMut(usize, &mut Region, &mut WorldgenRandom, i64),
    ) {
        self.decorate_observed(region, structures, &mut |_, _, _| {});
    }

    pub fn decorate_observed(
        &self,
        region: &mut Region,
        structures: &mut dyn FnMut(usize, &mut Region, &mut WorldgenRandom, i64),
        placed_one: &mut dyn FnMut(usize, PlacedId, &Region),
    ) {
        let [chunk_x, chunk_z] = region.center();
        let origin = [chunk_x << 4, region.min_y(), chunk_z << 4];
        let mut random = WorldgenRandom::new(XoroshiroRandom::new(0));
        let decoration_seed = random.set_decoration_seed(region.seed(), origin[0], origin[2]);
        let present = region.possible_biomes();
        let biomes: Vec<Cow<Vec<Vec<StepFeature>>>> = self
            .settings
            .iter()
            .filter(|(biome, _)| present.has(*biome))
            .map(|(biome, steps)| {
                if self.adjusted.is_none() && has_tagged_step(*biome) {
                    Cow::Owned(biome_steps(*biome))
                } else {
                    Cow::Borrowed(steps)
                }
            })
            .collect();
        let steps = self.order.steps();
        let has = |biome: Biome, placed: PlacedId| self.has_feature(biome, placed);
        for step in 0..DECORATION_STEPS.max(steps.len()) {
            structures(step, region, &mut random, decoration_seed);
            let Some(features) = steps.get(step) else {
                continue;
            };
            let mut indices = BTreeSet::new();
            for listed in &biomes {
                if let Some(listed) = listed.get(step) {
                    indices.extend(listed.iter().map(|&feature| {
                        self.order
                            .index(step, feature)
                            .unwrap_or_else(|| unsorted(features.len()))
                    }));
                }
            }
            for index in indices {
                random.set_feature_seed(decoration_seed, index, step);
                match features[index] {
                    StepFeature::Placed(placed) => {
                        place(region, &mut random, placed, origin, Some(&has));
                        placed_one(step, placed, region);
                    }
                    StepFeature::FillLayer { height, state } => {
                        fill_layer(region, origin, height, state)
                    }
                }
            }
        }
    }
}

fn biome_steps(biome: Biome) -> Vec<Vec<StepFeature>> {
    biome_features(biome)
        .steps
        .iter()
        .map(|step| {
            step.members()
                .iter()
                .map(|&placed| StepFeature::Placed(placed))
                .collect()
        })
        .collect()
}

fn has_tagged_step(biome: Biome) -> bool {
    biome_features(biome).steps.iter().any(IdSet::is_tagged)
}

fn unsorted(sorted: usize) -> ! {
    panic!(
        "{BIOME_DECORATION}: java.lang.IndexOutOfBoundsException: Index -1 out of bounds for length {sorted}"
    )
}

fn fill_layer(region: &mut Region, origin: [i32; 3], height: usize, state: BlockState) {
    let y = region.min_y() + height as i32;
    for dx in 0..16 {
        for dz in 0..16 {
            let position = [origin[0] + dx, y, origin[2] + dz];
            if region.block(position).is_air() {
                region.set_block(position, state, UPDATE_CLIENTS);
            }
        }
    }
}

pub fn placed_feature(name: &str) -> Option<PlacedId> {
    placed_names()
        .iter()
        .position(|placed| *placed == name)
        .map(|index| index as PlacedId)
}

pub fn place_feature<L: FeatureLevel>(
    level: &mut L,
    random: &mut L::Random,
    placed: PlacedId,
    origin: [i32; 3],
) -> bool {
    place(level, random, placed, origin, None)
}
