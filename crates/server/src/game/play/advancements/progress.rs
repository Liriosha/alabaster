use calcite_advancements::AdvancementDefinition;
use calcite_java::{
    copied_capacity, grown_capacity, hash_map_order, hash_map_order_in, string_hash,
};

pub struct Progress {
    obtained: Vec<Option<i64>>,
    order: Vec<usize>,
}

impl Progress {
    pub fn fresh(definition: &AdvancementDefinition) -> Progress {
        let hashes: Vec<i32> = definition
            .criteria
            .iter()
            .map(|criterion| criterion.hash)
            .collect();
        Progress {
            obtained: vec![None; hashes.len()],
            order: hash_map_order(&hashes),
        }
    }

    pub fn loaded(definition: &AdvancementDefinition, saved: &[(String, i64)]) -> Progress {
        let saved_hashes: Vec<i32> = saved.iter().map(|(name, _)| string_hash(name)).collect();
        let mut obtained = vec![None; definition.criteria.len()];
        let mut inserted: Vec<usize> = Vec::new();
        for index in hash_map_order(&saved_hashes) {
            let (name, time) = &saved[index];
            if let Some(criterion) = definition
                .criteria
                .iter()
                .position(|criterion| *criterion.name == **name)
            {
                obtained[criterion] = Some(*time);
                inserted.push(criterion);
            }
        }
        for criterion in 0..definition.criteria.len() {
            if !inserted.contains(&criterion) {
                inserted.push(criterion);
            }
        }
        let capacity = grown_capacity(copied_capacity(saved.len()), inserted.len());
        let hashes: Vec<i32> = inserted
            .iter()
            .map(|&criterion| definition.criteria[criterion].hash)
            .collect();
        Progress {
            obtained,
            order: hash_map_order_in(&hashes, capacity)
                .into_iter()
                .map(|index| inserted[index])
                .collect(),
        }
    }

    pub fn grant(&mut self, criterion: usize, now: i64) -> bool {
        let slot = &mut self.obtained[criterion];
        if slot.is_some() {
            return false;
        }
        *slot = Some(now);
        true
    }

    pub fn revoke(&mut self, criterion: usize) -> bool {
        self.obtained[criterion].take().is_some()
    }

    pub fn remaining(&self) -> Vec<usize> {
        self.order
            .iter()
            .copied()
            .filter(|&criterion| self.obtained[criterion].is_none())
            .collect()
    }

    pub fn completed(&self) -> Vec<usize> {
        self.order
            .iter()
            .copied()
            .filter(|&criterion| self.obtained[criterion].is_some())
            .collect()
    }

    pub fn is_criterion_done(&self, criterion: usize) -> bool {
        self.obtained[criterion].is_some()
    }

    pub fn is_done(&self, definition: &AdvancementDefinition) -> bool {
        !definition.requirements.is_empty()
            && definition.requirements.iter().all(|group| {
                group
                    .iter()
                    .any(|&criterion| self.obtained[usize::from(criterion)].is_some())
            })
    }

    pub fn obtained_criteria<'a>(
        &'a self,
        definition: &'a AdvancementDefinition,
    ) -> Vec<(&'a str, i64)> {
        let obtained: Vec<(&'a str, i64)> = self
            .criteria(definition)
            .filter_map(|(name, time)| Some((name, time?)))
            .collect();
        let hashes: Vec<i32> = obtained.iter().map(|(name, _)| string_hash(name)).collect();
        hash_map_order(&hashes)
            .into_iter()
            .map(|index| obtained[index])
            .collect()
    }

    pub fn criteria<'a>(
        &'a self,
        definition: &'a AdvancementDefinition,
    ) -> impl Iterator<Item = (&'a str, Option<i64>)> + 'a {
        self.order.iter().map(move |&criterion| {
            (
                &*definition.criteria[criterion].name,
                self.obtained[criterion],
            )
        })
    }
}
