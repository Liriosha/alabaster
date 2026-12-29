use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Fields};
use calcite_java::json::JsonElement;
use calcite_loot::decode::LootDecoder;
use calcite_loot::decode::holders::identifier;

use crate::definition::{Instance, Rewards};
use crate::display::{DecodedDisplay, display};
use crate::requirements::{requirements, validate};
use crate::triggers::criterion;

pub struct Decoded {
    pub parent: Option<String>,
    pub display: Option<DecodedDisplay>,
    pub rewards: Rewards,
    pub criteria: Vec<(String, Instance)>,
    pub requirements: Vec<Vec<String>>,
    pub telemetry: bool,
}

pub fn advancement(input: &JsonElement, decoder: &LootDecoder) -> Result<Decoded, String> {
    match json::map(input).flat_map(|members| fields(members, decoder)) {
        DataResult::Success(decoded) => valid(&decoded).map(|()| decoded),
        DataResult::Error(message, partial) => {
            let message = message.render();
            match partial.map(|decoded| valid(&decoded)) {
                Some(Err(problem)) => Err(format!("{message}; {problem}")),
                _ => Err(message),
            }
        }
    }
}

fn valid(decoded: &Decoded) -> Result<(), String> {
    validate_tree_rules(decoded)?;
    let names: Vec<String> = decoded
        .criteria
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    validate(&decoded.requirements, &names)
}

fn fields<'a>(members: &'a Members, decoder: &LootDecoder) -> DataResult<'a, Decoded> {
    let mut fields = Fields::new();
    let parent = fields.take(json::optional_field(members, "parent", identifier));
    let display = fields.take(json::optional_field(members, "display", |input| {
        display(input, decoder)
    }));
    let rewards = fields.take(json::defaulted_field(
        members,
        "rewards",
        Rewards::default,
        |input| rewards(input, decoder),
    ));
    let criteria = fields.take(json::field(members, "criteria", |input| {
        criteria(input, decoder)
    }));
    let requirements = fields.take(json::optional_field(members, "requirements", requirements));
    let telemetry = fields.take(json::defaulted_field(
        members,
        "sends_telemetry_event",
        || false,
        json::boolean,
    ));
    fields.finish(|| {
        let criteria = criteria?;
        let requirements = requirements?.unwrap_or_else(|| {
            criteria
                .iter()
                .map(|(name, _)| vec![name.clone()])
                .collect()
        });
        Some(Decoded {
            parent: parent?,
            display: display?,
            rewards: rewards?,
            criteria,
            requirements,
            telemetry: telemetry?,
        })
    })
}

fn criteria<'a>(
    input: &'a JsonElement,
    decoder: &LootDecoder,
) -> DataResult<'a, Vec<(String, Instance)>> {
    json::unbounded_map(input, |value| criterion(value, decoder)).flat_map(|found| {
        if found.is_empty() {
            DataResult::fixed("Advancement criteria cannot be empty")
        } else {
            DataResult::Success(found)
        }
    })
}

fn rewards<'a>(input: &'a JsonElement, decoder: &LootDecoder) -> DataResult<'a, Rewards> {
    json::map(input).flat_map(|members| {
        let mut fields = Fields::new();
        let experience = fields.take(json::defaulted_field(
            members,
            "experience",
            || 0,
            json::int,
        ));
        let loot = fields.take(json::defaulted_field(
            members,
            "loot",
            Box::default,
            |input| decoder.nested_tables(input).map(Vec::into_boxed_slice),
        ));
        let recipes = fields.take(json::defaulted_field(
            members,
            "recipes",
            Vec::new,
            |input| {
                json::list(input, |recipe| {
                    identifier(recipe).map(|id| id.into_boxed_str())
                })
            },
        ));
        let function = fields.take(json::optional_field(members, "function", identifier));
        fields.finish(|| {
            Some(Rewards {
                experience: experience?,
                loot: loot?,
                recipes: recipes?.into_boxed_slice(),
                function: function?.map(String::into_boxed_str),
            })
        })
    })
}

fn validate_tree_rules(decoded: &Decoded) -> Result<(), String> {
    let root = decoded.parent.is_none();
    let background = decoded
        .display
        .as_ref()
        .is_some_and(|display| display.background.is_some());
    if root && decoded.display.is_some() && !background {
        return Err("Visible advancement roots must have background".to_owned());
    }
    if !root && background {
        return Err("Only advancement roots can have background".to_owned());
    }
    Ok(())
}
