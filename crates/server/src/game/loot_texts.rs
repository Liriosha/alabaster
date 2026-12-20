use std::borrow::Cow;

use calcite_loot::{EntityParams, EntityTarget, EntityText, ResolvedText, SharedText};
use calcite_nbt::Tag;

use super::Game;
use super::commands::{CommandSource, Target, exception_text};
use super::component::{Decoding, decode, encode};

const SYNTAX_EXCEPTION: &str = "com.mojang.brigadier.exceptions.CommandSyntaxException";

impl Game {
    pub(in crate::game) fn resolve_loot_texts(&self, params: &mut EntityParams) {
        self.resolve_texts_from(params, &calcite_loot::entity_texts());
    }

    pub(in crate::game) fn texts_resolved<'p>(
        &self,
        params: &'p EntityParams,
    ) -> Cow<'p, EntityParams> {
        let texts = calcite_loot::entity_texts();
        if texts.is_empty() {
            return Cow::Borrowed(params);
        }
        let mut resolved = params.clone();
        self.resolve_texts_from(&mut resolved, &texts);
        Cow::Owned(resolved)
    }

    pub(in crate::game) fn resolve_texts_from(
        &self,
        params: &mut EntityParams,
        texts: &[SharedText],
    ) {
        for text in texts {
            if params
                .texts
                .iter()
                .any(|resolved| resolved.text == text.address())
            {
                continue;
            }
            let Some(uuid) = params.target(text.target).map(|facts| facts.uuid) else {
                continue;
            };
            let Some(source) = self.name_resolution_source(uuid) else {
                continue;
            };
            params.texts.push(self.resolved_text(&source, text));
        }
    }

    pub(in crate::game) fn own_texts(&self, target: Target) -> Vec<ResolvedText> {
        let texts = calcite_loot::entity_texts();
        let mut own = texts
            .iter()
            .filter(|text| text.target == EntityTarget::This)
            .peekable();
        if own.peek().is_none() {
            return Vec::new();
        }
        let Some(view) = self.view(target) else {
            return Vec::new();
        };
        let source = CommandSource::name_resolution(target, view, &self.shared);
        own.map(|text| self.resolved_text(&source, text)).collect()
    }

    fn resolved_text(&self, source: &CommandSource, text: &EntityText) -> ResolvedText {
        let lines = text
            .lines
            .iter()
            .map(|line| self.resolve_loot_line(source, line))
            .collect();
        ResolvedText {
            text: text.address(),
            lines,
        }
    }

    fn name_resolution_source(&self, uuid: u128) -> Option<CommandSource> {
        let target = self.target_by_uuid(uuid)?;
        let view = self.view(target)?;
        Some(CommandSource::name_resolution(target, view, &self.shared))
    }

    fn resolve_loot_line(&self, source: &CommandSource, line: &Tag) -> Result<Tag, String> {
        let Ok(component) = decode(&Decoding::new(), line).into_result() else {
            return Ok(line.clone());
        };
        match self.resolve_component(source, &component) {
            Ok(resolved) => Ok(encode(&resolved)),
            Err(error) => Err(format!("{SYNTAX_EXCEPTION}: {}", exception_text(&error))),
        }
    }
}
