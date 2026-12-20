use std::borrow::Cow;

use calcite_nbt::Tag;

use super::super::Game;
use super::super::commands::nbt_path::NbtPath;
use super::super::commands::{CommandError, CommandSource, exception_text, failure};
use super::super::commands::{Target, View};
use super::super::pretty_nbt::{Styling, pretty};
use super::super::scoreboard::NumberFormat;
use super::{
    Argument, Component, Contents, DataSource, Decoding, HoverEvent, ScoreName, Style, decode,
    default_separator,
};
use crate::log;

const DEPTH_LIMIT: usize = 100;
const RESOLVED_LIMIT: i32 = 65536;
const WILDCARD: &str = "*";
const NOT_SINGLE_ENTITY: &str = "argument.entity.toomany";
const NBT_SEPARATOR: &str = ", ";
const INDEX_EXCEPTION: &str = "java.lang.StringIndexOutOfBoundsException";
const STATE_EXCEPTION: &str = "java.lang.IllegalStateException";
const SYNTAX_EXCEPTION: &str = "com.mojang.brigadier.exceptions.CommandSyntaxException";

struct Resolution<'s> {
    source: &'s CommandSource,
    score_entity: Option<Target>,
    resolved: i32,
}

struct Nbt<'c> {
    path: &'c NbtPath,
    interpret: bool,
    plain: bool,
    separator: Option<&'c Component>,
    source: &'c DataSource,
}

impl Game {
    pub(in crate::game) fn resolve_component(
        &self,
        source: &CommandSource,
        component: &Component,
    ) -> Result<Component, CommandError> {
        self.resolve_component_for(source, source.entity, component)
    }

    pub(in crate::game) fn resolve_component_for(
        &self,
        source: &CommandSource,
        score_entity: Option<Target>,
        component: &Component,
    ) -> Result<Component, CommandError> {
        let mut resolution = Resolution {
            source,
            score_entity,
            resolved: 0,
        };
        self.resolve(&mut resolution, component, 0)
    }

    fn resolve(
        &self,
        resolution: &mut Resolution,
        component: &Component,
        depth: usize,
    ) -> Result<Component, CommandError> {
        if depth > DEPTH_LIMIT {
            return Ok(component.clone());
        }
        let mut result = self.resolve_contents(resolution, &component.contents, depth + 1)?;
        for sibling in &component.siblings {
            let sibling = self.resolve(resolution, sibling, depth + 1)?;
            result.siblings.push(sibling);
        }
        let style = self.resolve_style(resolution, &component.style, depth)?;
        Ok(result.with_style(&style))
    }

    fn resolve_optional(
        &self,
        resolution: &mut Resolution,
        component: Option<&Component>,
        depth: usize,
    ) -> Result<Option<Component>, CommandError> {
        component
            .map(|component| self.resolve(resolution, component, depth))
            .transpose()
    }

    fn resolve_contents(
        &self,
        resolution: &mut Resolution,
        contents: &Contents,
        depth: usize,
    ) -> Result<Component, CommandError> {
        Ok(match contents {
            Contents::Text(_) | Contents::Keybind(_) => Component::from(contents.clone()),
            Contents::Translatable {
                key,
                fallback,
                args,
            } => {
                let mut resolved = Vec::with_capacity(args.len());
                for argument in args {
                    resolved.push(match argument {
                        Argument::Value(value) => Argument::Value(value.clone()),
                        Argument::Component(component) => Argument::Component(Box::new(
                            self.resolve(resolution, component, depth)?,
                        )),
                    });
                }
                Component::from(Contents::Translatable {
                    key: key.clone(),
                    fallback: fallback.clone(),
                    args: resolved,
                })
            }
            Contents::Score { name, objective } => {
                let owner = match name {
                    ScoreName::Selector(pattern) => {
                        let found = self.find_entities(&pattern.selector, resolution.source)?;
                        match found.as_slice() {
                            [] => pattern.source.clone(),
                            [target] => self
                                .view(*target)
                                .map_or_else(String::new, View::scoreboard_name),
                            _ => return Err(failure(NOT_SINGLE_ENTITY, Vec::new())),
                        }
                    }
                    ScoreName::Name(name) if name == WILDCARD => {
                        let entity = resolution.score_entity.and_then(|target| self.view(target));
                        entity.map_or_else(|| name.clone(), View::scoreboard_name)
                    }
                    ScoreName::Name(name) => name.clone(),
                };
                let objective = self.scoreboard.objective(objective);
                let score =
                    objective.and_then(|objective| self.scoreboard.score(&owner, &objective.name));
                match (objective, score) {
                    (Some(objective), Some(score)) => {
                        let format = score
                            .number_format
                            .as_deref()
                            .or(objective.number_format.as_ref());
                        NumberFormat::format(format, score.value)
                    }
                    _ => Component::empty(),
                }
            }
            Contents::Selector { pattern, separator } => {
                let separator = self.resolve_optional(resolution, separator.as_deref(), depth)?;
                let entities = self.find_entities(&pattern.selector, resolution.source)?;
                self.format_names(&entities, separator.unwrap_or_else(default_separator))
            }
            Contents::Nbt {
                path,
                interpret,
                plain,
                separator,
                source,
            } => {
                let nbt = Nbt {
                    path,
                    interpret: *interpret,
                    plain: *plain,
                    separator: separator.as_deref(),
                    source,
                };
                self.resolve_nbt(resolution, &nbt, depth)?
            }
            Contents::Object {
                atlas,
                sprite,
                fallback,
            } => Component::from(Contents::Object {
                atlas: atlas.clone(),
                sprite: sprite.clone(),
                fallback: self
                    .resolve_optional(resolution, fallback.as_deref(), depth)?
                    .map(Box::new),
            }),
            Contents::PlayerHead {
                profile,
                hat,
                fallback,
            } => Component::from(Contents::PlayerHead {
                profile: profile.clone(),
                hat: *hat,
                fallback: self
                    .resolve_optional(resolution, fallback.as_deref(), depth)?
                    .map(Box::new),
            }),
        })
    }

    fn resolve_nbt(
        &self,
        resolution: &mut Resolution,
        nbt: &Nbt,
        depth: usize,
    ) -> Result<Component, CommandError> {
        if resolution.resolved > RESOLVED_LIMIT {
            return Ok(Component::empty());
        }
        resolution.resolved += 1;
        let found = self.nbt_elements(resolution, nbt)?;
        let separator = self
            .resolve_optional(resolution, nbt.separator, depth)?
            .unwrap_or_else(|| Component::literal(NBT_SEPARATOR.to_owned()));
        let mut parts = Vec::new();
        for tag in &found {
            if !nbt.interpret {
                parts.push(pretty(
                    tag,
                    if nbt.plain {
                        Styling::Plain
                    } else {
                        Styling::Rich
                    },
                ));
                continue;
            }
            if let Some(part) = self.interpret(resolution, tag, depth)? {
                parts.push(part);
            }
        }
        let mut parts = parts.into_iter();
        let Some(mut result) = parts.next() else {
            return Ok(Component::empty());
        };
        for part in parts {
            result.siblings.push(separator.clone());
            result.siblings.push(part);
        }
        Ok(result)
    }

    fn nbt_elements(&self, resolution: &Resolution, nbt: &Nbt) -> Result<Vec<Tag>, CommandError> {
        let data: Vec<Cow<Tag>> = match nbt.source {
            DataSource::Entity(pattern) => self
                .find_entities(&pattern.selector, resolution.source)?
                .into_iter()
                .filter_map(|target| self.target_data(target))
                .map(|data| Cow::Owned(Tag::Compound(data)))
                .collect(),
            DataSource::Block(_, coordinates) => {
                let level = resolution.source.level;
                let pos = coordinates.block_pos(resolution.source);
                let world = &self.shared.world.levels[level];
                match world.block_entity(pos).filter(|_| world.has_chunk_at(pos)) {
                    Some(entity) => {
                        vec![Cow::Owned(Tag::Compound(entity.save_with_full_metadata()))]
                    }
                    None => Vec::new(),
                }
            }
            DataSource::Storage(id) => {
                self.load_storage(id);
                vec![self.storage_data(id)]
            }
        };
        Ok(data
            .iter()
            .filter_map(|data| nbt.path.get(data).ok())
            .flatten()
            .map(Cow::into_owned)
            .collect())
    }

    fn interpret(
        &self,
        resolution: &mut Resolution,
        tag: &Tag,
        depth: usize,
    ) -> Result<Option<Component>, CommandError> {
        let decoding = Decoding::new();
        let decoded = decode(&decoding, tag).into_result();
        if let Some(message) = decoding.thrown() {
            parse_failed(tag, INDEX_EXCEPTION, &message);
            return Ok(None);
        }
        let component = match decoded {
            Ok(component) => component,
            Err(message) => {
                parse_failed(tag, STATE_EXCEPTION, &message);
                return Ok(None);
            }
        };
        match self.resolve(resolution, &component, depth) {
            Ok(resolved) => Ok(Some(resolved)),
            Err(error) => {
                parse_failed(tag, SYNTAX_EXCEPTION, &exception_text(&error));
                Ok(None)
            }
        }
    }

    fn format_names(&self, entities: &[Target], separator: Component) -> Component {
        let names = entities
            .iter()
            .filter_map(|&target| self.view(target).map(|view| view.display_component(self)));
        let mut names: Vec<Component> = names.collect();
        if names.len() == 1 {
            return names.remove(0);
        }
        let mut result = Component::empty();
        for (index, name) in names.into_iter().enumerate() {
            if index != 0 {
                result.siblings.push(separator.clone());
            }
            result.siblings.push(name);
        }
        result
    }

    fn resolve_style(
        &self,
        resolution: &mut Resolution,
        style: &Style,
        depth: usize,
    ) -> Result<Style, CommandError> {
        let mut style = style.clone();
        if let Some(event) = &style.hover_event
            && let HoverEvent::Text(text) = event.as_ref()
        {
            let text = self.resolve(resolution, text, depth + 1)?;
            style.hover_event = Some(Box::new(HoverEvent::Text(text)));
        }
        Ok(style)
    }
}

fn parse_failed(tag: &Tag, exception: &str, message: &str) {
    log::warn(&format!(
        "Failed to parse component: {tag}
{exception}: {message}"
    ));
}
