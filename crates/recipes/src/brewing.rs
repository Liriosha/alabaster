use std::any::Any;
use std::sync::Arc;

use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Fields};
use calcite_data::StackTest;
use calcite_items::{ItemStack, ItemTest};
use calcite_java::json::JsonElement;
use calcite_loot::decode::potion_contents_test;

use crate::parts::{Source, ingredient_field, stack_field};
use crate::recipe::{Decoded, Station};

struct PotionIngredient {
    item: Source,
    test: Option<StackTest>,
}

fn stack_test(test: ItemTest) -> StackTest {
    Arc::new(move |stack: &dyn Any| {
        stack
            .downcast_ref::<ItemStack>()
            .is_some_and(|stack| test.matches(stack))
    })
}

fn potion_ingredient(input: &JsonElement) -> DataResult<'_, PotionIngredient> {
    json::map(input).flat_map(|members| {
        let mut fields = Fields::new();
        let item = ingredient_field(&mut fields, members, "item");
        let test = fields.take(json::optional_field(
            members,
            "potion_contents",
            potion_contents_test,
        ));
        fields.finish(|| {
            Some(PotionIngredient {
                item: item?,
                test: test?.map(stack_test),
            })
        })
    })
}

pub fn brewing(members: &Members) -> DataResult<'_, Decoded> {
    let mut fields = Fields::new();
    let input = fields.take(json::field(members, "input", potion_ingredient));
    let reagent = fields.take(json::field(members, "reagent", potion_ingredient));
    let result = stack_field(&mut fields, members, "output");
    fields.finish(|| {
        let (input, reagent, result) = (input?, reagent?, result?);
        let station = Station::Brewing {
            input: input.item.items.clone(),
            input_test: input.test,
            reagent: reagent.item.items.clone(),
            reagent_test: reagent.test,
            result,
        };
        let mut decoded = Decoded::special(station);
        decoded
            .properties
            .push(("minecraft:brewing_input", input.item));
        decoded
            .properties
            .push(("minecraft:brewing_reagent", reagent.item));
        Some(decoded)
    })
}
