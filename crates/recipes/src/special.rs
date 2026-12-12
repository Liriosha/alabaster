use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Fields, Message};
use calcite_data::{CraftingRule, Ingredient};
use calcite_java::json::JsonElement;

use crate::parts::{
    Source, bounds, enumerated, ingredient, ingredient_field, stack_field, transmute_result,
};
use crate::recipe::{Decoded, Station};

const SHAPES: [&str; 5] = ["small_ball", "large_ball", "star", "creeper", "burst"];
const GENERATIONS: (i32, i32) = (0, 2);
const DEFAULT_GENERATIONS: (Option<i32>, Option<i32>) = (Some(0), Some(1));

fn items(source: Option<Source>) -> Option<Ingredient> {
    source.map(|source| source.items)
}

fn special(rule: CraftingRule) -> Decoded {
    Decoded::special(Station::Crafting(rule))
}

pub fn decode<'a>(kind: &str, members: &'a Members) -> DataResult<'a, Decoded> {
    let mut fields = Fields::new();
    let mut take = |name: &'static str| items(ingredient_field(&mut fields, members, name));
    let rule = match kind {
        "minecraft:crafting_special_repairitem" => Some(CraftingRule::Repair),
        "minecraft:crafting_special_firework_rocket" => {
            let (shell, fuel, star) = (take("shell"), take("fuel"), take("star"));
            let result = stack_field(&mut fields, members, "result");
            (|| {
                Some(CraftingRule::FireworkRocket {
                    shell: shell?,
                    fuel: fuel?,
                    star: star?,
                    result: result?,
                })
            })()
        }
        "minecraft:crafting_special_firework_star" => return star(members),
        "minecraft:crafting_special_firework_star_fade" => {
            let (target, dye) = (take("target"), take("dye"));
            let result = stack_field(&mut fields, members, "result");
            (|| {
                Some(CraftingRule::FireworkStarFade {
                    target: target?,
                    dye: dye?,
                    result: result?,
                })
            })()
        }
        "minecraft:crafting_special_bookcloning" => {
            let (source, material) = (take("source"), take("material"));
            let generations = fields.take(json::defaulted_field(
                members,
                "allowed_generations",
                || DEFAULT_GENERATIONS,
                |input| bounds(input, GENERATIONS),
            ));
            let result = stack_field(&mut fields, members, "result");
            (|| {
                let (min, max) = generations?;
                Some(CraftingRule::BookCloning {
                    source: source?,
                    material: material?,
                    generations: (min.unwrap_or(GENERATIONS.0), max.unwrap_or(GENERATIONS.1)),
                    result: result?,
                })
            })()
        }
        "minecraft:crafting_special_shielddecoration" => {
            let (banner, target) = (take("banner"), take("target"));
            let result = stack_field(&mut fields, members, "result");
            (|| {
                Some(CraftingRule::ShieldDecoration {
                    banner: banner?,
                    target: target?,
                    result: result?,
                })
            })()
        }
        "minecraft:crafting_special_bannerduplicate" => {
            let banner = take("banner");
            let result = stack_field(&mut fields, members, "result");
            (|| {
                Some(CraftingRule::BannerDuplicate {
                    banner: banner?,
                    result: result?,
                })
            })()
        }
        "minecraft:crafting_decorated_pot" => {
            let (back, left, right, front) =
                (take("back"), take("left"), take("right"), take("front"));
            let result = stack_field(&mut fields, members, "result");
            (|| {
                Some(CraftingRule::DecoratedPot {
                    sides: [back?, left?, right?, front?],
                    result: result?,
                })
            })()
        }
        _ => {
            let (map, material) = (take("map"), take("material"));
            let result = fields.take(json::field(members, "result", transmute_result));
            (|| {
                let result = result?;
                Some(CraftingRule::MapExtending {
                    map: map?,
                    material: material?,
                    item: result.item,
                    count: result.count,
                    patch: result.patch,
                })
            })()
        }
    };
    fields.finish(|| rule.map(special))
}

fn shapes(input: &JsonElement) -> DataResult<'_, Vec<(u16, Ingredient)>> {
    json::map(input).flat_map(|members| {
        let mut read = Vec::new();
        let mut failed = Vec::new();
        let mut messages: Vec<Message> = Vec::new();
        for (name, value) in members {
            let key = JsonElement::String(name.clone());
            let shape = enumerated(&key, &SHAPES).detach();
            let decoded = ingredient(value);
            match (shape, decoded) {
                (DataResult::Success(shape), DataResult::Success(source)) => {
                    read.push((shape as u16, source.items))
                }
                (shape, decoded) => {
                    failed.push((name.clone(), value.clone()));
                    for result in [shape.map(|_| ()), decoded.map(|_| ())] {
                        if let DataResult::Error(message, _) = result {
                            messages.push(message);
                        }
                    }
                }
            }
        }
        match messages.into_iter().reduce(Message::append) {
            None => DataResult::Success(read),
            Some(message) => {
                let missed = json::object_text(&failed);
                DataResult::Error(
                    Message::new(move || format!("{} missed input: {missed}", message.render())),
                    Some(read),
                )
            }
        }
    })
}

fn star(members: &Members) -> DataResult<'_, Decoded> {
    let mut fields = Fields::new();
    let shapes = fields.take(json::field(members, "shapes", shapes));
    let mut take = |name: &'static str| items(ingredient_field(&mut fields, members, name));
    let (trail, twinkle, fuel, dye) = (take("trail"), take("twinkle"), take("fuel"), take("dye"));
    let result = stack_field(&mut fields, members, "result");
    fields.finish(|| {
        Some(special(CraftingRule::FireworkStar {
            shapes: shapes?.into_boxed_slice(),
            trail: trail?,
            twinkle: twinkle?,
            fuel: fuel?,
            dye: dye?,
            result: result?,
        }))
    })
}
