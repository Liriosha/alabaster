use calcite_data::Direction;
use calcite_random::RandomSource;

use crate::definition::TemplateId;
use crate::geometry::{BoundingBox, Mirror, Rotation, template_box};
use crate::jigsaw::JigsawPiece;
use crate::kind::PieceKind;
use crate::legacy::LegacyData;
use crate::legacy::mineshaft::Shaft;
use calcite_worldgen::template::{template, template_name};

pub struct Piece {
    pub kind: PieceKind,
    pub bb: BoundingBox,
    pub orientation: Option<Direction>,
    pub gen_depth: i32,
    pub data: PieceData,
}

pub enum PieceData {
    Plain,
    Template(TemplatePiece),
    Jigsaw(Box<JigsawPiece>),
    Legacy(LegacyData),
}

pub struct TemplatePiece {
    pub template: TemplateId,
    pub position: [i32; 3],
    pub rotation: Rotation,
    pub mirror: Mirror,
    pub pivot: [i32; 3],
    pub name: &'static str,
    pub extra: LegacyData,
}

impl TemplatePiece {
    pub fn new(
        template: TemplateId,
        position: [i32; 3],
        rotation: Rotation,
        mirror: Mirror,
        pivot: [i32; 3],
    ) -> TemplatePiece {
        TemplatePiece {
            template,
            position,
            rotation,
            mirror,
            pivot,
            name: template_name(template),
            extra: LegacyData::None,
        }
    }

    pub fn with(self, extra: LegacyData) -> TemplatePiece {
        TemplatePiece { extra, ..self }
    }

    pub fn bounding_box(&self) -> BoundingBox {
        let size = template(self.template).size;
        template_box(self.position, self.rotation, self.pivot, self.mirror, size)
    }
}

impl Piece {
    pub fn new(kind: PieceKind, gen_depth: i32, bb: BoundingBox) -> Piece {
        Piece {
            kind,
            bb,
            orientation: None,
            gen_depth,
            data: PieceData::Plain,
        }
    }

    pub fn oriented(
        kind: PieceKind,
        gen_depth: i32,
        bb: BoundingBox,
        orientation: Direction,
        data: LegacyData,
    ) -> Piece {
        Piece {
            kind,
            bb,
            orientation: Some(orientation),
            gen_depth,
            data: PieceData::Legacy(data),
        }
    }

    pub fn template(kind: PieceKind, gen_depth: i32, template: TemplatePiece) -> Piece {
        Piece {
            kind,
            bb: template.bounding_box(),
            orientation: Some(Direction::North),
            gen_depth,
            data: PieceData::Template(template),
        }
    }

    pub fn move_by(&mut self, dx: i32, dy: i32, dz: i32) {
        self.bb.move_by(dx, dy, dz);
        let position = match &mut self.data {
            PieceData::Jigsaw(jigsaw) => &mut jigsaw.position,
            PieceData::Template(template) => &mut template.position,
            PieceData::Legacy(LegacyData::Mineshaft {
                shaft: Shaft::Room { entrances },
                ..
            }) => {
                for entrance in entrances {
                    entrance.move_by(dx, dy, dz);
                }
                return;
            }
            PieceData::Plain | PieceData::Legacy(_) => return,
        };
        *position = [position[0] + dx, position[1] + dy, position[2] + dz];
    }

    pub fn description(&self) -> Option<String> {
        match &self.data {
            PieceData::Template(template) => Some(template.name.to_owned()),
            PieceData::Jigsaw(jigsaw) => Some(jigsaw.description()),
            PieceData::Plain | PieceData::Legacy(_) => None,
        }
    }
}

pub fn find_collision<'a>(pieces: &'a [Piece], bb: &BoundingBox) -> Option<&'a Piece> {
    pieces.iter().find(|piece| piece.bb.intersects(bb))
}

pub fn bounding_box(pieces: &[Piece]) -> BoundingBox {
    BoundingBox::encapsulating(pieces.iter().map(|piece| &piece.bb))
        .expect("Unable to calculate boundingbox without pieces")
}

pub fn offset_vertically(pieces: &mut [Piece], dy: i32) {
    for piece in pieces {
        piece.move_by(0, dy, 0);
    }
}

pub fn move_below_sea_level(
    pieces: &mut [Piece],
    sea_level: i32,
    min_y: i32,
    random: &mut impl RandomSource,
    offset: i32,
) -> i32 {
    let max_y = sea_level - offset;
    let bb = bounding_box(pieces);
    let mut top = bb.y_span() + min_y + 1;
    if top < max_y {
        top += random.next_int_bounded(max_y - top);
    }
    let dy = top - bb.max_y;
    offset_vertically(pieces, dy);
    dy
}

pub fn move_inside_heights(
    pieces: &mut [Piece],
    random: &mut impl RandomSource,
    lowest: i32,
    highest: i32,
) {
    let bb = bounding_box(pieces);
    let span = highest - lowest + 1 - bb.y_span();
    let bottom = if span > 1 {
        lowest + random.next_int_bounded(span)
    } else {
        lowest
    };
    offset_vertically(pieces, bottom - bb.min_y);
}
