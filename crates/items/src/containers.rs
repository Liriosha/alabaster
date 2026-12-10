use calcite_data::ContainerKind;

use crate::bundle::Bundle;
use crate::stack::ItemStack;
use crate::value::Value;

const CONTAINER: &str = "minecraft:container";
const BUNDLE_CONTENTS: &str = "minecraft:bundle_contents";
const CHARGED_PROJECTILES: &str = "minecraft:charged_projectiles";

fn component_name(kind: ContainerKind) -> &'static str {
    match kind {
        ContainerKind::Container => CONTAINER,
        ContainerKind::BundleContents => BUNDLE_CONTENTS,
        ContainerKind::ChargedProjectiles => CHARGED_PROJECTILES,
    }
}

fn empty_slot() -> ItemStack {
    ItemStack::new(0, 0, crate::value::Patch::default())
}

impl ItemStack {
    pub fn container_items(&self, kind: ContainerKind) -> Option<Vec<ItemStack>> {
        match self.component(component_name(kind))? {
            Value::List(items) => Some(
                items
                    .iter()
                    .map(|item| {
                        if item.is_absent() {
                            empty_slot()
                        } else {
                            ItemStack::from_template(item)
                        }
                    })
                    .collect(),
            ),
            _ => unreachable!("container contents are a list"),
        }
    }

    pub fn set_container_items(
        &mut self,
        kind: ContainerKind,
        items: Vec<ItemStack>,
    ) -> Result<(), &'static str> {
        match kind {
            ContainerKind::Container => self.set_container_slots(&items),
            ContainerKind::BundleContents => {
                let mut bundle = Bundle::empty();
                for mut stack in items {
                    bundle.try_insert(&mut stack)?;
                }
                return self.set_bundle(bundle);
            }
            ContainerKind::ChargedProjectiles => self.set_charged_projectiles(&items),
        }
        Ok(())
    }

    pub(crate) fn set_container_slots(&mut self, items: &[ItemStack]) {
        let last = items
            .iter()
            .rposition(|stack| !stack.is_empty())
            .map_or(0, |last| last + 1);
        let slots = items[..last]
            .iter()
            .map(|stack| {
                if stack.is_empty() {
                    Value::Absent
                } else {
                    stack.to_value()
                }
            })
            .collect();
        self.set_component(CONTAINER, Value::List(slots));
    }
}
