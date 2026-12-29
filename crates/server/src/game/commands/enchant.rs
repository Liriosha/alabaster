use calcite_data::{enchantment_rules, entry_id, tags};
use calcite_items::enchantments_compatible;
use calcite_nbt::Tag;
use calcite_protocol::plain_text;

use super::super::Game;
use super::super::item_display::hover_name;
use super::super::text::Text;
use super::arguments::{entity, identifier, integer};
use super::message::{CommandError, failure, string};
use super::{Ctx, Executor, Target, View};

const TARGETS: &str = "targets";
const ENCHANTMENT: &str = "enchantment";
const LEVEL: &str = "level";
const REGISTRY: &str = "minecraft:enchantment";
const CURSE: &str = "minecraft:curse";
const SPACE: &str = " ";

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("enchant targets enchantment", |game, context| {
        enchant(game, context, 1)
    }),
    ("enchant targets enchantment level", |game, context| {
        enchant(game, context, integer(context, LEVEL))
    }),
];

fn enchant(game: &mut Game, context: &Ctx, level: i32) -> Result<i32, CommandError> {
    let targets = game.get_entities(entity(context, TARGETS), &context.source)?;
    let key = identifier(context, ENCHANTMENT);
    let enchantment =
        entry_id(REGISTRY, key).unwrap_or_else(|| panic!("{key} is a parsed enchantment"));
    let max_level = enchantment_rules(enchantment).max_level;
    if level > max_level {
        return Err(failure(
            "commands.enchant.failed.level",
            vec![Tag::Int(level), Tag::Int(max_level)],
        ));
    }
    let single = targets.len() == 1;
    let mut tracked = Vec::new();
    for target in targets {
        match enchant_held(game, target, enchantment, level) {
            Held::Enchanted => tracked.push((target, 1)),
            Held::NotLiving if single => {
                return Err(failure(
                    "commands.enchant.failed.entity",
                    vec![string(&plain_text(&game.display_name_of(target)))],
                ));
            }
            Held::Nothing if single => {
                return Err(failure(
                    "commands.enchant.failed.itemless",
                    vec![string(&plain_text(&game.display_name_of(target)))],
                ));
            }
            Held::Incompatible(name) if single => {
                return Err(failure(
                    "commands.enchant.failed.incompatible",
                    vec![string(&name)],
                ));
            }
            Held::NotLiving | Held::Nothing | Held::Incompatible(_) => {}
        }
    }
    if tracked.is_empty() {
        return Err(failure("commands.enchant.failed", Vec::new()));
    }
    let name = full_name(enchantment, level);
    Ok(game.send_tracked_values(
        &context.source,
        &tracked,
        |target, _| {
            Text::translatable(
                "commands.enchant.success.single",
                vec![name.clone(), target],
            )
            .into_tag()
        },
        |count, _| {
            Text::translatable(
                "commands.enchant.success.multiple",
                vec![name.clone(), Tag::Int(count)],
            )
            .into_tag()
        },
    ))
}

enum Held {
    Enchanted,
    NotLiving,
    Nothing,
    Incompatible(String),
}

fn enchant_held(game: &mut Game, target: Target, enchantment: u32, level: i32) -> Held {
    if !game.view(target).is_some_and(View::is_living) {
        return Held::NotLiving;
    }
    let Some(stack) = game.main_hand_mut(target) else {
        return Held::Nothing;
    };
    let compatible = stack
        .enchantments_for_crafting()
        .iter()
        .all(|&(existing, _)| enchantments_compatible(existing, enchantment));
    if !stack.can_enchant(enchantment) || !compatible {
        return Held::Incompatible(plain_text(&hover_name(stack)));
    }
    stack.enchant(enchantment, level);
    Held::Enchanted
}

fn full_name(enchantment: u32, level: i32) -> Tag {
    let rules = enchantment_rules(enchantment);
    let curse = tags()
        .get(REGISTRY, CURSE)
        .is_some_and(|entries| entries.contains(&enchantment));
    let mut name = match rules.description.clone() {
        Tag::Compound(compound) => compound,
        other => [("text".to_owned(), other)].into_iter().collect(),
    };
    if name.get("color").is_none() {
        name.insert(
            "color".to_owned(),
            Tag::String(if curse { "red" } else { "gray" }.to_owned()),
        );
    }
    if level != 1 || rules.max_level != 1 {
        let mut extra = match name.remove("extra") {
            Some(Tag::List(extra)) => extra,
            _ => Vec::new(),
        };
        extra.push(Tag::String(SPACE.to_owned()));
        extra
            .push(Text::translatable(&format!("enchantment.level.{level}"), Vec::new()).into_tag());
        name.insert("extra".to_owned(), Tag::List(extra));
    }
    Tag::Compound(name)
}
