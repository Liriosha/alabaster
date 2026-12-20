use calcite_items::{ItemStack, Value};

use super::Level;
use super::blocks::Pos;
use super::drops::{LootSite, center};
use super::loot_thrown::LootThrown;

pub struct Resolvable<'a> {
    pub component: &'a str,
    pub index: usize,
}

enum Amount<'a> {
    Int(i32),
    Float(f32),
    Provider(&'a str),
    Absent,
}

fn amount<'a>(stack: &'a ItemStack, resolvable: &Resolvable<'_>) -> Amount<'a> {
    let Some(Value::Record(fields)) = stack.component(resolvable.component) else {
        return Amount::Absent;
    };
    let Some(Value::Choice(_, value)) = fields.get(resolvable.index) else {
        return Amount::Absent;
    };
    match value.as_ref() {
        Value::Int(amount) => Amount::Int(*amount),
        Value::Float(amount) => Amount::Float(*amount),
        Value::String(key) => Amount::Provider(key),
        _ => Amount::Absent,
    }
}

impl Level {
    pub(in crate::world) fn container_site(&self, pos: Pos) -> LootSite {
        let block = self
            .block_entity(pos)
            .map(|entity| (entity.state, Some(entity.loot())));
        LootSite {
            origin: center(pos),
            entity: None,
            block,
        }
    }

    pub(in crate::world) fn resolved_int(
        &mut self,
        stack: &ItemStack,
        resolvable: Resolvable<'_>,
        site: impl FnOnce(&Level) -> LootSite,
        default: i32,
    ) -> Result<i32, LootThrown> {
        Ok(match amount(stack, &resolvable) {
            Amount::Int(amount) => amount,
            Amount::Provider(key) => match calcite_loot::context_int_provider(key) {
                Some(provider) => {
                    let site = site(self);
                    self.compute(&site, |params, random| {
                        calcite_loot::computed_int(&provider, params, random)
                    })?
                    .unwrap_or(0)
                }
                None => default,
            },
            Amount::Float(_) | Amount::Absent => default,
        })
    }

    pub(in crate::world) fn resolved_float(
        &mut self,
        stack: &ItemStack,
        resolvable: Resolvable<'_>,
        site: impl FnOnce(&Level) -> LootSite,
        default: f32,
    ) -> Result<f32, LootThrown> {
        Ok(match amount(stack, &resolvable) {
            Amount::Float(amount) => amount,
            Amount::Provider(key) => match calcite_loot::context_float_provider(key) {
                Some(provider) => {
                    let site = site(self);
                    let computed = self.compute(&site, |params, random| {
                        calcite_loot::computed_float(&provider, params, random)
                    })?;
                    computed
                        .ok()
                        .filter(|value| value.is_finite())
                        .unwrap_or(0.0)
                }
                None => default,
            },
            Amount::Int(_) | Amount::Absent => default,
        })
    }
}
