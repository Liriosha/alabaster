mod blocks;
mod conditions;
mod items;
mod modifiers;
mod relations;
mod store;

use super::bossbar::suggest_bars;
use super::scoreboard::suggest_holders;
use super::suggestions::Suggester;
use super::{Executor, Filter, Modifier};

pub use store::Store;

const CONDITIONS: [&str; 2] = ["if", "unless"];
const COMPARISONS: [&str; 5] = ["=", "<", "<=", ">", ">="];

pub fn executors() -> Vec<(String, Executor)> {
    conditions::conditions().executors
}

pub fn suggesters() -> Vec<(String, Suggester)> {
    let mut list: Vec<(String, Suggester)> = vec![
        (
            "execute store result score targets".to_owned(),
            suggest_holders,
        ),
        (
            "execute store success score targets".to_owned(),
            suggest_holders,
        ),
        ("execute store result bossbar id".to_owned(), suggest_bars),
        ("execute store success bossbar id".to_owned(), suggest_bars),
    ];
    for condition in CONDITIONS {
        list.push((format!("execute {condition} score target"), suggest_holders));
        for comparison in COMPARISONS {
            let path =
                format!("execute {condition} score target targetObjective {comparison} source");
            list.push((path, suggest_holders));
        }
    }
    list
}

pub fn filters() -> Vec<(String, Filter)> {
    conditions::conditions().filters
}

pub fn modifiers() -> Vec<(String, Modifier)> {
    let mut list = modifiers::modifiers();
    list.extend(conditions::conditions().modifiers);
    list.extend(store::modifiers());
    list.push((
        "execute summon entity".to_owned(),
        super::summon::summon_and_redirect,
    ));
    list
}
