use calcite_java::hash_map_order;
use calcite_protocol::play::{self, AdvancementProgress};

use calcite_advancements::AdvancementSet;

use super::{PlayerAdvancements, take_ordered};

const VISIBILITY_DEPTH: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rule {
    Show,
    Hide,
    NoChange,
}

fn hash_ordered(set: &AdvancementSet, items: Vec<u16>) -> Vec<u16> {
    let hashes: Vec<i32> = items.iter().map(|&item| set.get(item).hash).collect();
    hash_map_order(&hashes)
        .into_iter()
        .map(|index| items[index])
        .collect()
}

impl PlayerAdvancements {
    pub fn flush(&mut self, show: bool) -> Option<Vec<u8>> {
        let reset = self.first_packet;
        if !reset && self.roots_to_update.is_empty() && self.progress_changed.is_empty() {
            return None;
        }
        self.first_packet = false;
        let mut added = Vec::new();
        let mut removed = Vec::new();
        for root in take_ordered(&mut self.roots_to_update) {
            let mut outputs = Vec::new();
            let mut rules = vec![Rule::NoChange; VISIBILITY_DEPTH];
            self.evaluate(root, &mut rules, &mut outputs);
            for (node, visible) in outputs {
                let index = usize::from(node);
                if visible && !self.visible[index] {
                    self.visible[index] = true;
                    added.push(node);
                    self.progress_changed.insert(self.marked(node));
                } else if !visible && self.visible[index] {
                    self.visible[index] = false;
                    removed.push(node);
                }
            }
        }
        let progressed: Vec<u16> = take_ordered(&mut self.progress_changed)
            .into_iter()
            .filter(|&advancement| self.visible[usize::from(advancement)])
            .collect();
        if added.is_empty() && removed.is_empty() && progressed.is_empty() {
            return None;
        }
        let set = self.set.clone();
        for &advancement in &progressed {
            self.progress(advancement);
        }
        let added: Vec<&[u8]> = hash_ordered(&set, added)
            .into_iter()
            .map(|node| &*set.get(node).entry)
            .collect();
        let removed: Vec<&str> = hash_ordered(&set, removed)
            .into_iter()
            .map(|node| &*set.get(node).name)
            .collect();
        let progress: Vec<AdvancementProgress> = hash_ordered(&set, progressed)
            .into_iter()
            .map(|advancement| AdvancementProgress {
                id: &set.get(advancement).name,
                criteria: self.progress[&advancement]
                    .criteria(set.get(advancement))
                    .collect(),
            })
            .collect();
        Some(
            play::update_advancements(reset, &added, &removed, &progress, show)
                .expect("advancement and criterion names are short"),
        )
    }

    fn evaluate(&self, node: u16, rules: &mut Vec<Rule>, outputs: &mut Vec<(u16, bool)>) -> bool {
        let definition = self.definition(node);
        let self_done = self.is_done(node);
        let rule = match &definition.display {
            None => Rule::Hide,
            Some(_) if self_done => Rule::Show,
            Some(display) if display.hidden => Rule::Hide,
            Some(_) => Rule::NoChange,
        };
        rules.push(rule);
        let mut any_done = self_done;
        for &child in &definition.children {
            any_done |= self.evaluate(child, rules, outputs);
        }
        let inherited = rules
            .iter()
            .rev()
            .take(VISIBILITY_DEPTH)
            .find(|rule| **rule != Rule::NoChange)
            == Some(&Rule::Show);
        rules.pop();
        outputs.push((node, any_done || inherited));
        any_done
    }
}
