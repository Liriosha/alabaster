use calcite_brigadier::Suggestions;
use calcite_data::registry;

use super::super::arguments::GAME_MODES;
use super::super::message::Message;
use super::super::suggestions::{Builder, suggest_matching, suggest_resources, tooltip};
use super::ENTITY_TYPES;
use super::options::OPTIONS;
use super::parser::SelectorParser;

const SELECTORS: [(&str, &str); 6] = [
    ("@p", "argument.entity.selector.nearestPlayer"),
    ("@a", "argument.entity.selector.allPlayers"),
    ("@r", "argument.entity.selector.randomPlayer"),
    ("@s", "argument.entity.selector.self"),
    ("@e", "argument.entity.selector.allEntities"),
    ("@n", "argument.entity.selector.nearestEntity"),
];
const SORTS: [&str; 4] = ["nearest", "furthest", "random", "arbitrary"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Suggest {
    Nothing,
    NameOrSelector,
    Name,
    Selector,
    OpenOptions,
    OptionsKeyOrClose,
    OptionsKey,
    OptionsNextOrClose,
    Sort,
    GameMode,
    Type,
}

impl<'a> SelectorParser<'_, 'a> {
    pub fn suggestions(
        mut self,
        builder: &Builder<'a>,
        names: impl Fn(&mut Builder<'a>),
    ) -> Suggestions<Message> {
        let _ = self.read();
        let mut builder = builder.create_offset(self.reader.cursor());
        match self.suggest {
            Suggest::Nothing => {}
            Suggest::NameOrSelector => {
                names(&mut builder);
                if self.allow_selectors {
                    fill_selectors(&mut builder);
                }
            }
            Suggest::Name => {
                let mut names_builder = builder.create_offset(self.start_position);
                names(&mut names_builder);
                builder.add(names_builder);
            }
            Suggest::Selector => {
                let mut selectors = builder.create_offset(builder.start() - 1);
                fill_selectors(&mut selectors);
                builder.add(selectors);
            }
            Suggest::OpenOptions => builder.suggest("["),
            Suggest::OptionsKeyOrClose => {
                builder.suggest("]");
                self.suggest_option_names(&mut builder);
            }
            Suggest::OptionsKey => self.suggest_option_names(&mut builder),
            Suggest::OptionsNextOrClose => {
                builder.suggest(",");
                builder.suggest("]");
            }
            Suggest::Sort => suggest_matching(SORTS, &mut builder),
            Suggest::GameMode => self.suggest_game_modes(&mut builder),
            Suggest::Type => self.suggest_types(&mut builder),
        }
        builder.build()
    }

    fn suggest_option_names(&self, builder: &mut Builder) {
        let prefix = builder.remaining_lower().to_owned();
        for (name, option) in OPTIONS {
            if self.can_use(option) && name.starts_with(&prefix) {
                let description = tooltip(&format!("argument.entity.options.{name}.description"));
                builder.suggest_with(&format!("{name}="), description);
            }
        }
    }

    fn suggest_game_modes(&self, builder: &mut Builder) {
        let lower = builder.remaining_lower().to_owned();
        let mut normal = self.game_mode_option.can_parse_element(false);
        let mut inverted = self.game_mode_option.can_parse_element(true);
        let prefix = match lower.strip_prefix('!') {
            Some(rest) => {
                normal = false;
                rest
            }
            None => {
                if !lower.is_empty() {
                    inverted = false;
                }
                &lower
            }
        };
        for mode in GAME_MODES {
            if mode.starts_with(prefix) {
                if inverted {
                    builder.suggest(&format!("!{mode}"));
                }
                if normal {
                    builder.suggest(mode);
                }
            }
        }
    }

    fn suggest_types(&self, builder: &mut Builder) {
        let types = registry(ENTITY_TYPES).map_or(&[][..], |types| types.entries);
        if self.type_option.can_parse_element(true) {
            suggest_resources(types.iter().copied(), builder, "!");
        }
        if self.type_option.can_parse_element(false) {
            suggest_resources(types.iter().copied(), builder, "");
        }
        if self.type_option.can_parse_any_tag() {
            let tags = calcite_data::tags();
            let allowed: Vec<&str> = tags
                .names(ENTITY_TYPES)
                .filter(|name| self.type_option.can_parse_tag(name))
                .collect();
            if !allowed.is_empty() {
                suggest_resources(allowed.iter().copied(), builder, "#");
                suggest_resources(allowed.iter().copied(), builder, "!#");
            }
        }
    }
}

fn fill_selectors(builder: &mut Builder) {
    for (selector, description) in SELECTORS {
        builder.suggest_with(selector, tooltip(description));
    }
}
