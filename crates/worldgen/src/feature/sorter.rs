use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::Hash;

type Node = (usize, usize);

pub struct FeatureOrder<F> {
    steps: Vec<Vec<F>>,
    indices: Vec<HashMap<F, usize>>,
}

impl<F: Copy + Eq + Hash> FeatureOrder<F> {
    pub fn new(biomes: &[Vec<Vec<F>>]) -> FeatureOrder<F> {
        let mut feature_index: HashMap<F, usize> = HashMap::new();
        let mut features: Vec<F> = Vec::new();
        let mut edges: BTreeMap<Node, BTreeSet<Node>> = BTreeMap::new();
        let mut max_step = 0;
        for steps in biomes {
            max_step = max_step.max(steps.len());
            let mut list: Vec<Node> = Vec::new();
            for (step, listed) in steps.iter().enumerate() {
                for &feature in listed {
                    let next = feature_index.len();
                    let index = *feature_index.entry(feature).or_insert_with(|| {
                        features.push(feature);
                        next
                    });
                    list.push((step, index));
                }
            }
            for (position, node) in list.iter().enumerate() {
                let targets = edges.entry(*node).or_default();
                if let Some(next) = list.get(position + 1) {
                    targets.insert(*next);
                }
            }
        }
        let mut discovered = BTreeSet::new();
        let mut visiting = BTreeSet::new();
        let mut sorted = Vec::new();
        for &node in edges.keys() {
            assert!(
                !visit(&edges, &mut discovered, &mut visiting, &mut sorted, node),
                "Feature order cycle found"
            );
        }
        sorted.reverse();
        let steps: Vec<Vec<F>> = (0..max_step)
            .map(|step| {
                sorted
                    .iter()
                    .filter(|node| node.0 == step)
                    .map(|node| features[node.1])
                    .collect()
            })
            .collect();
        let indices = steps
            .iter()
            .map(|listed| {
                listed
                    .iter()
                    .enumerate()
                    .map(|(index, &feature)| (feature, index))
                    .collect()
            })
            .collect();
        FeatureOrder { steps, indices }
    }

    pub fn steps(&self) -> &[Vec<F>] {
        &self.steps
    }

    pub fn index(&self, step: usize, feature: F) -> Option<usize> {
        self.indices[step].get(&feature).copied()
    }
}

fn visit(
    edges: &BTreeMap<Node, BTreeSet<Node>>,
    discovered: &mut BTreeSet<Node>,
    visiting: &mut BTreeSet<Node>,
    sorted: &mut Vec<Node>,
    node: Node,
) -> bool {
    if discovered.contains(&node) {
        return false;
    }
    if !visiting.insert(node) {
        return true;
    }
    if let Some(targets) = edges.get(&node) {
        for &next in targets {
            if visit(edges, discovered, visiting, sorted, next) {
                return true;
            }
        }
    }
    visiting.remove(&node);
    discovered.insert(node);
    sorted.push(node);
    false
}
