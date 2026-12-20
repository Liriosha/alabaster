use calcite_nbt::Tag;

use crate::EntityText;
use crate::context::LootContext;
use crate::random::LootRandom;

const RESOLVE_FAILED: &str = "Failed to resolve text component";

pub fn resolved<R: LootRandom>(
    text: Option<&EntityText>,
    context: &LootContext<'_, R>,
) -> Option<Vec<Tag>> {
    let text = text?;
    let entity = context.params.entity?;
    entity.target(text.target)?;
    let level = context.params.level;
    let found = entity
        .texts
        .iter()
        .find(|resolved| resolved.text == text.address())?;
    let lines = found
        .lines
        .iter()
        .zip(&text.lines)
        .map(|(line, original)| match line {
            Ok(resolved) => resolved.clone(),
            Err(message) => {
                level.log_warn(&format!("{RESOLVE_FAILED}\n{message}"));
                original.clone()
            }
        });
    Some(lines.collect())
}
