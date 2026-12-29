use calcite_codec::DataResult;
use calcite_nbt::Tag;
use calcite_protocol::write_varint;

use crate::ItemStack;
use crate::components;
use crate::components::shared::{BOOL, EXACT_COMPONENTS, FLOAT, INT, ITEM, POSITIVE_INT};
use crate::decode::{Stored, decode};
use crate::patch;
use crate::schema::{
    Preset, Schema, always, defaulted, lenient, lenient_defaulted, list, required,
};
use crate::stack::STACK;
use crate::to_nbt::to_nbt;
use crate::value::{Patch, Value};

const DEFAULT_MAX_USES: i32 = 4;
const DEFAULT_XP: i32 = 1;

static COST: Schema = Schema::Record(&[
    required("id", &ITEM),
    always("count", &POSITIVE_INT, Preset::Int(1)),
    defaulted("components", &EXACT_COMPONENTS, Preset::EmptyPatch),
]);

static OFFER: Schema = Schema::Record(&[
    required("buy", &COST),
    lenient("buyB", &COST),
    required("sell", &STACK),
    lenient_defaulted("uses", &INT, Preset::Int(0)),
    lenient_defaulted("maxUses", &INT, Preset::Int(DEFAULT_MAX_USES)),
    lenient_defaulted("rewardExp", &BOOL, Preset::Bool(true)),
    lenient_defaulted("specialPrice", &INT, Preset::Int(0)),
    lenient_defaulted("demand", &INT, Preset::Int(0)),
    lenient_defaulted("priceMultiplier", &FLOAT, Preset::Float(0.0)),
    lenient_defaulted("xp", &INT, Preset::Int(DEFAULT_XP)),
]);

static OFFER_LIST: Schema = list(&OFFER);

static OFFERS: Schema = Schema::Record(&[defaulted("Recipes", &OFFER_LIST, Preset::EmptyList)]);

#[derive(Clone, Debug, PartialEq)]
pub struct ItemCost {
    pub item: u32,
    pub count: i32,
    pub components: Patch,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MerchantOffer {
    pub cost_a: ItemCost,
    pub cost_b: Option<ItemCost>,
    pub result: ItemStack,
    pub uses: i32,
    pub max_uses: i32,
    pub reward_exp: bool,
    pub special_price: i32,
    pub demand: i32,
    pub price_multiplier: f32,
    pub xp: i32,
}

fn int(value: &Value) -> i32 {
    match value {
        Value::Int(value) => *value,
        _ => unreachable!("the schema decodes an int"),
    }
}

impl ItemCost {
    pub fn stack(&self) -> ItemStack {
        ItemStack::new(self.item, self.count, self.components.clone())
    }

    pub fn test(&self, stack: &ItemStack) -> bool {
        stack.item == self.item
            && self.components.0.iter().all(|(id, expected)| {
                expected
                    .as_ref()
                    .is_none_or(|expected| stack.has_exact_component(*id, expected))
            })
    }

    fn of(value: &Value) -> ItemCost {
        let Value::Reference(item) = value.field(0) else {
            unreachable!("a cost names its item");
        };
        let components = match value.field(2) {
            Value::Patch(patch) => patch.clone(),
            _ => Patch::default(),
        };
        ItemCost {
            item: *item,
            count: int(value.field(1)),
            components,
        }
    }

    fn value(&self) -> Value {
        Value::Record(vec![
            Value::Reference(self.item),
            Value::Int(self.count),
            Value::Patch(self.components.clone()),
        ])
    }

    fn write(&self, out: &mut Vec<u8>) {
        write_varint(out, self.item as i32);
        write_varint(out, self.count);
        let expected: Vec<(u16, &Value)> = self
            .components
            .0
            .iter()
            .filter_map(|(id, value)| Some((*id, value.as_ref()?)))
            .collect();
        write_varint(out, expected.len() as i32);
        for (id, value) in expected {
            write_varint(out, i32::from(id));
            patch::write_component(components::component(id), value, out);
        }
    }
}

impl MerchantOffer {
    pub fn new(
        cost_a: ItemCost,
        cost_b: Option<ItemCost>,
        result: ItemStack,
        max_uses: i32,
        xp: i32,
        price_multiplier: f32,
    ) -> MerchantOffer {
        MerchantOffer {
            cost_a,
            cost_b,
            result,
            uses: 0,
            max_uses,
            reward_exp: true,
            special_price: 0,
            demand: 0,
            price_multiplier,
            xp,
        }
    }

    pub fn base_cost_a(&self) -> ItemStack {
        self.cost_a.stack()
    }

    pub fn cost_a(&self) -> ItemStack {
        let stack = self.cost_a.stack();
        let count = self.modified_cost_count(&stack);
        stack.copy_with_count(count)
    }

    pub fn cost_b(&self) -> Option<ItemStack> {
        self.cost_b.as_ref().map(ItemCost::stack)
    }

    fn modified_cost_count(&self, stack: &ItemStack) -> i32 {
        let base = self.cost_a.count;
        let demand =
            ((base.wrapping_mul(self.demand) as f32 * self.price_multiplier) as f64).floor() as i32;
        base.wrapping_add(demand.max(0))
            .wrapping_add(self.special_price)
            .clamp(1, stack.max_stack_size())
    }

    pub fn update_demand(&mut self) {
        self.demand = self
            .demand
            .wrapping_add(self.uses)
            .wrapping_sub(self.max_uses.wrapping_sub(self.uses));
    }

    pub fn out_of_stock(&self) -> bool {
        self.uses >= self.max_uses
    }

    pub fn needs_restock(&self) -> bool {
        self.uses > 0
    }

    pub fn satisfied_by(&self, buy_a: Option<&ItemStack>, buy_b: Option<&ItemStack>) -> bool {
        let Some(buy_a) = buy_a.filter(|stack| self.cost_a.test(stack)) else {
            return false;
        };
        if buy_a.count < self.modified_cost_count(&self.cost_a.stack()) {
            return false;
        }
        match &self.cost_b {
            None => buy_b.is_none(),
            Some(cost) => buy_b.is_some_and(|stack| cost.test(stack) && stack.count >= cost.count),
        }
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        self.cost_a.write(out);
        ItemStack::write_optional(Some(&self.result), out);
        match &self.cost_b {
            Some(cost) => {
                out.push(1);
                cost.write(out);
            }
            None => out.push(0),
        }
        out.push(u8::from(self.out_of_stock()));
        for value in [self.uses, self.max_uses, self.xp, self.special_price] {
            out.extend_from_slice(&value.to_be_bytes());
        }
        out.extend_from_slice(&self.price_multiplier.to_be_bytes());
        out.extend_from_slice(&self.demand.to_be_bytes());
    }

    fn of(value: &Value) -> MerchantOffer {
        let cost_b = match value.field(1) {
            Value::Absent => None,
            cost => Some(ItemCost::of(cost)),
        };
        let Value::Bool(reward_exp) = value.field(5) else {
            unreachable!("rewardExp is a bool");
        };
        let Value::Float(price_multiplier) = value.field(8) else {
            unreachable!("priceMultiplier is a float");
        };
        MerchantOffer {
            cost_a: ItemCost::of(value.field(0)),
            cost_b,
            result: ItemStack::from_value(value.field(2).clone()),
            uses: int(value.field(3)),
            max_uses: int(value.field(4)),
            reward_exp: *reward_exp,
            special_price: int(value.field(6)),
            demand: int(value.field(7)),
            price_multiplier: *price_multiplier,
            xp: int(value.field(9)),
        }
    }

    fn value(&self) -> Value {
        Value::Record(vec![
            self.cost_a.value(),
            self.cost_b.as_ref().map_or(Value::Absent, ItemCost::value),
            self.result.to_value(),
            Value::Int(self.uses),
            Value::Int(self.max_uses),
            Value::Bool(self.reward_exp),
            Value::Int(self.special_price),
            Value::Int(self.demand),
            Value::Float(self.price_multiplier),
            Value::Int(self.xp),
        ])
    }
}

pub fn decode_exact_components(tag: &Tag) -> Result<Patch, String> {
    match decode(&Stored, &EXACT_COMPONENTS, tag).into_result()? {
        Value::Patch(patch) => Ok(patch),
        _ => unreachable!("exact components decode to a patch"),
    }
}

pub fn decode_offers(tag: &Tag) -> Option<Vec<MerchantOffer>> {
    decode_offers_reported(tag).result_or_partial()
}

pub fn decode_offers_reported(tag: &Tag) -> DataResult<'_, Vec<MerchantOffer>> {
    decode(&Stored, &OFFERS, tag).map(|decoded| {
        let Value::List(offers) = decoded.field(0) else {
            unreachable!("the offers record holds a list");
        };
        offers.iter().map(MerchantOffer::of).collect()
    })
}

pub fn encode_offers(offers: &[MerchantOffer]) -> Tag {
    let list = Value::List(offers.iter().map(MerchantOffer::value).collect());
    to_nbt(&OFFERS, &Value::Record(vec![list])).into_java_order()
}

pub fn write_offers(offers: &[MerchantOffer], out: &mut Vec<u8>) {
    write_varint(out, offers.len() as i32);
    for offer in offers {
        offer.write(out);
    }
}
