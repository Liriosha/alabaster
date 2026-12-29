use calcite_nbt::{Compound, Tag};
use calcite_worldgen::template::{template, template_id};

use super::element::{decode, encode};
use super::names::{
    LIQUID_SETTINGS, MIRRORS, OCEAN_RUIN_TYPES, PROJECTIONS, ROTATIONS, VERTICAL_PLACEMENTS,
    name_of, value_of,
};
use super::{Problem, Writer};
use crate::definition::TemplateId;
use crate::geometry::{Mirror, Rotation};
use crate::jigsaw::{JigsawPiece, Junction};
use crate::kind::PieceKind;
use crate::legacy::LegacyData;
use crate::legacy::ruined_portal::PortalProperties;
use crate::legacy::{end_city, mansion};
use crate::piece::TemplatePiece;
use crate::tuning::legacy;

fn rotation_key(kind: PieceKind) -> &'static str {
    if kind == PieceKind::RuinedPortal {
        "Rotation"
    } else {
        "Rot"
    }
}

fn mirror_key(kind: PieceKind) -> Option<&'static str> {
    match kind {
        PieceKind::RuinedPortal => Some("Mirror"),
        PieceKind::WoodlandMansionPiece => Some("Mi"),
        _ => None,
    }
}

fn short_name_prefix(kind: PieceKind) -> &'static str {
    match kind {
        PieceKind::EndCityPiece => end_city::PREFIX,
        PieceKind::WoodlandMansionPiece => mansion::PREFIX,
        _ => "",
    }
}

pub fn save_template(kind: PieceKind, piece: &TemplatePiece, tag: &mut Writer) {
    let [x, y, z] = piece.position;
    tag.int("TPX", x);
    tag.int("TPY", y);
    tag.int("TPZ", z);
    tag.string("Template", piece.name);
    tag.string(rotation_key(kind), name_of(&ROTATIONS, piece.rotation));
    if let Some(key) = mirror_key(kind) {
        tag.string(key, name_of(&MIRRORS, piece.mirror));
    }
    match &piece.extra {
        LegacyData::Shipwreck {
            beached,
            height_adjusted,
        } => {
            tag.boolean("isBeached", *beached);
            tag.boolean("height_adjusted", *height_adjusted);
        }
        LegacyData::OceanRuin {
            integrity,
            warm,
            large,
        } => {
            tag.put("Integrity", Tag::Float(*integrity));
            tag.string("BiomeType", name_of(&OCEAN_RUIN_TYPES, *warm));
            tag.boolean("IsLarge", *large);
        }
        LegacyData::RuinedPortal {
            placement,
            properties,
        } => {
            tag.string(
                "VerticalPlacement",
                name_of(&VERTICAL_PLACEMENTS, *placement),
            );
            let mut saved = Writer::default();
            saved.boolean("cold", properties.cold);
            saved.put("mossiness", Tag::Float(properties.mossiness));
            saved.boolean("air_pocket", properties.air_pocket);
            saved.boolean("overgrown", properties.overgrown);
            saved.boolean("vines", properties.vines);
            saved.boolean(
                "replace_with_blackstone",
                properties.replace_with_blackstone,
            );
            tag.put("Properties", Tag::Compound(saved.0));
        }
        LegacyData::EndCity { overwrite } => tag.boolean("OW", *overwrite),
        _ => {}
    }
}

fn template_named(name: &str) -> Option<TemplateId> {
    Some(template_id(name))
}

fn qualified(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

fn pivot(kind: PieceKind, id: TemplateId) -> [i32; 3] {
    match kind {
        PieceKind::Igloo => {
            let igloo = &legacy().igloo;
            [&igloo.top, &igloo.ladder, &igloo.laboratory]
                .into_iter()
                .find(|part| part.template.0 == id)
                .map_or([0; 3], |part| part.pivot)
        }
        PieceKind::ShipwreckPiece => legacy().shipwreck.pivot,
        PieceKind::RuinedPortal => {
            let [x, _, z] = template(id).size;
            [x / 2, 0, z / 2]
        }
        _ => [0; 3],
    }
}

fn extra(kind: PieceKind, tag: &Compound) -> Option<LegacyData> {
    let flag = |key: &str| tag.boolean(key).unwrap_or(false);
    Some(match kind {
        PieceKind::ShipwreckPiece => LegacyData::Shipwreck {
            beached: flag("isBeached"),
            height_adjusted: flag("height_adjusted"),
        },
        PieceKind::OceanRuin => LegacyData::OceanRuin {
            integrity: tag.float("Integrity").unwrap_or(0.0),
            warm: value_of(&OCEAN_RUIN_TYPES, tag.string("BiomeType")?)?,
            large: flag("IsLarge"),
        },
        PieceKind::RuinedPortal => {
            let saved = tag.compound("Properties")?;
            let properties = PortalProperties {
                cold: saved.boolean("cold")?,
                mossiness: saved.float("mossiness")?,
                air_pocket: saved.boolean("air_pocket")?,
                overgrown: saved.boolean("overgrown")?,
                vines: saved.boolean("vines")?,
                replace_with_blackstone: saved.boolean("replace_with_blackstone")?,
            };
            let placement = value_of(&VERTICAL_PLACEMENTS, tag.string("VerticalPlacement")?)?;
            LegacyData::RuinedPortal {
                placement,
                properties,
            }
        }
        PieceKind::EndCityPiece => LegacyData::EndCity {
            overwrite: flag("OW"),
        },
        _ => LegacyData::None,
    })
}

pub fn load_template(kind: PieceKind, tag: &Compound) -> Option<TemplatePiece> {
    let prefix = short_name_prefix(kind);
    let stored = tag.string("Template").unwrap_or_default();
    let full = if prefix.is_empty() {
        qualified(stored)
    } else {
        format!("{prefix}{stored}")
    };
    let template = template_named(&full)?;
    let position = [
        tag.int("TPX").unwrap_or(0),
        tag.int("TPY").unwrap_or(0),
        tag.int("TPZ").unwrap_or(0),
    ];
    let rotation: Rotation = value_of(&ROTATIONS, tag.string(rotation_key(kind))?)?;
    let mirror = match mirror_key(kind) {
        Some(key) => value_of(&MIRRORS, tag.string(key)?)?,
        None => Mirror::None,
    };
    let mut piece = TemplatePiece::new(template, position, rotation, mirror, pivot(kind, template))
        .with(extra(kind, tag)?);
    piece.name = &piece.name[prefix.len()..];
    Some(piece)
}

pub fn save_jigsaw(jigsaw: &JigsawPiece, tag: &mut Writer) {
    let [x, y, z] = jigsaw.position;
    tag.int("PosX", x);
    tag.int("PosY", y);
    tag.int("PosZ", z);
    tag.int("ground_level_delta", jigsaw.ground_level_delta);
    tag.put("pool_element", Tag::Compound(encode(jigsaw.element)));
    tag.string("rotation", name_of(&ROTATIONS, jigsaw.rotation));
    let junctions = jigsaw
        .junctions
        .iter()
        .map(|junction| {
            let mut saved = Writer::default();
            saved.int("source_x", junction.source_x);
            saved.int("source_ground_y", junction.source_ground_y);
            saved.int("source_z", junction.source_z);
            saved.int("delta_y", junction.delta_y);
            saved.string("dest_proj", name_of(&PROJECTIONS, junction.dest_projection));
            Tag::Compound(saved.0)
        })
        .collect();
    tag.put("junctions", Tag::List(junctions));
    if !jigsaw.apply_waterlogging {
        tag.string("liquid_settings", name_of(&LIQUID_SETTINGS, false));
    }
}

pub fn load_jigsaw(tag: &Compound, problems: &mut Vec<Problem>) -> Option<JigsawPiece> {
    let read = decode(tag.get("pool_element")?);
    problems.extend(read.error.map(Problem::Error));
    let element = read.element?;
    let junctions = tag
        .list("junctions")
        .unwrap_or_default()
        .iter()
        .filter_map(|junction| match junction {
            Tag::Compound(junction) => Some(Junction {
                source_x: junction.int("source_x").unwrap_or(0),
                source_ground_y: junction.int("source_ground_y").unwrap_or(0),
                source_z: junction.int("source_z").unwrap_or(0),
                delta_y: junction.int("delta_y").unwrap_or(0),
                dest_projection: value_of(
                    &PROJECTIONS,
                    junction.string("dest_proj").unwrap_or_default(),
                )?,
            }),
            _ => None,
        })
        .collect();
    let apply_waterlogging = match tag.string("liquid_settings") {
        Some(name) => value_of(&LIQUID_SETTINGS, name)?,
        None => true,
    };
    Some(JigsawPiece {
        element,
        position: [
            tag.int("PosX").unwrap_or(0),
            tag.int("PosY").unwrap_or(0),
            tag.int("PosZ").unwrap_or(0),
        ],
        rotation: value_of(&ROTATIONS, tag.string("rotation")?)?,
        ground_level_delta: tag.int("ground_level_delta").unwrap_or(0),
        junctions,
        apply_waterlogging,
    })
}
