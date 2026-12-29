use crate::{SlotHolder, SlotSource};

use super::{BLOCK_ENTITY, Checker, SLOT_SOURCES, Scope, target_param};

const CONTAINER: &str = "container";

fn holder_param(holder: SlotHolder) -> &'static str {
    match holder {
        SlotHolder::Entity(target) => target_param(target),
        SlotHolder::BlockEntity => BLOCK_ENTITY,
        SlotHolder::Container => CONTAINER,
    }
}

pub fn holder(checker: &mut Checker<'_>, scope: &Scope, found: &SlotSource) {
    let SlotSource::Reference(id) = found else {
        return source(checker, scope, found);
    };
    let data = checker.data;
    checker.reference(scope, SLOT_SOURCES, id, |checker, scope| {
        if let Some((_, registered)) = data.slot_sources.iter().find(|(name, _)| **name == **id) {
            source(checker, scope, registered);
        }
    });
}

pub fn source(checker: &mut Checker<'_>, scope: &Scope, found: &SlotSource) {
    match found {
        SlotSource::Empty | SlotSource::Reference(_) => {}
        SlotSource::Group(terms) => {
            let terms_scope = scope.field("terms");
            for (index, term) in terms.iter().enumerate() {
                holder(checker, &terms_scope.index(index), term);
            }
        }
        SlotSource::Filtered(inner, _)
        | SlotSource::Limit(inner, _)
        | SlotSource::Contents(inner, _) => holder(checker, &scope.field("slot_source"), inner),
        SlotSource::Range { holder, .. } => checker.uses(scope, &[holder_param(*holder)]),
    }
}
