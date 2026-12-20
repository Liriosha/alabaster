use calcite_registries::value::Value;

use crate::feature::defs::{FeatureDef, FossilDef, TemplateEntryDef, TemplateFeatureDef};
use crate::tables::features::Features;
use crate::tables::leak;
use crate::tables::values::weighted;
use crate::template::geometry::Rotation;
use crate::template::{TemplateId, template_id};

fn rotation(value: &Value) -> Rotation {
    match value.text() {
        "none" => Rotation::None,
        "clockwise_90" => Rotation::Clockwise90,
        "180" => Rotation::Clockwise180,
        _ => Rotation::CounterClockwise90,
    }
}

fn templates(value: &Value) -> &'static [TemplateId] {
    leak::slice(
        value
            .items()
            .iter()
            .map(|name| template_id(name.text()))
            .collect(),
    )
}

fn entry(value: &Value) -> TemplateEntryDef {
    TemplateEntryDef {
        template: template_id(value.at(0).text()),
        rotations: leak::slice(value.at(1).items().iter().map(rotation).collect()),
    }
}

impl Features<'_, '_> {
    pub(super) fn templates(&mut self, kind: &str, body: &Value) -> Option<FeatureDef> {
        Some(match kind {
            "template" => FeatureDef::Template(leak::value(TemplateFeatureDef {
                templates: weighted(body.at(0), entry),
                processors: body.field(1).map(|list| self.processors.list(list)),
            })),
            "fossil" => FeatureDef::Fossil(leak::value(FossilDef {
                fossils: templates(body.at(0)),
                overlays: templates(body.at(1)),
                fossil_processors: self.processors.list(body.at(2)),
                overlay_processors: self.processors.list(body.at(3)),
                max_empty_corners: body.at(4).int(),
            })),
            _ => return None,
        })
    }
}
