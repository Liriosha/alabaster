use std::ops::Deref;

use calcite_brigadier::ContextChain;

use super::arguments::Value;
use super::{COMMANDS, CustomExecutor, CustomModifier, Executor, Filter, Modifier, Source};

#[derive(Clone, Copy)]
pub struct Stage {
    pub forks: bool,
    pub custom_modifier: Option<CustomModifier>,
    pub filter: Option<Filter>,
    pub modifier: Option<Modifier>,
}

pub struct Chain {
    links: ContextChain<Source, Value>,
    stages: Box<[Stage]>,
    pub custom_executor: Option<CustomExecutor>,
    pub executor: Option<Executor>,
}

impl Chain {
    pub fn new(links: ContextChain<Source, Value>) -> Chain {
        let stages = links
            .modifiers
            .iter()
            .map(|context| {
                let handlers = context.modifier.map(|node| COMMANDS.handlers(node));
                Stage {
                    forks: context.forks,
                    custom_modifier: handlers.and_then(|handlers| handlers.custom_modifier),
                    filter: handlers.and_then(|handlers| handlers.filter),
                    modifier: handlers.and_then(|handlers| handlers.modifier),
                }
            })
            .collect();
        let node = links
            .executable
            .command
            .expect("flattened chains end in a command");
        Chain {
            stages,
            custom_executor: COMMANDS.custom_executor(node),
            executor: COMMANDS.executor(node),
            links,
        }
    }

    pub fn stage(&self, index: usize) -> Stage {
        self.stages[index]
    }
}

impl Deref for Chain {
    type Target = ContextChain<Source, Value>;

    fn deref(&self) -> &ContextChain<Source, Value> {
        &self.links
    }
}
