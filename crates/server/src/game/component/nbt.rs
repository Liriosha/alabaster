use calcite_codec::{self as codec, DataResult, Fields, field, lenient_optional_field};
use calcite_nbt::Compound;

use super::super::commands::coordinates::{self, CoordinateType};
use super::super::commands::exception_text;
use super::super::commands::nbt_path::{Failure, NbtPath};
use super::decode::{Decoding, compile, decode, legacy_matcher, pattern};
use super::style::identifier;
use super::{Contents, DataSource};

const SOURCE_FIELD: &str = "source";
const BOTH_FLAGS: &str = "'interpret' and 'plain' flags can't be both on";

#[derive(Clone, Copy)]
enum SourceKind {
    Entity,
    Block,
    Storage,
}

const SOURCE_KINDS: [(&str, SourceKind); 3] = [
    ("entity", SourceKind::Entity),
    ("block", SourceKind::Block),
    ("storage", SourceKind::Storage),
];

pub(super) fn contents<'a>(decoding: &Decoding, map: &'a Compound) -> DataResult<'a, Contents> {
    let mut fields = Fields::new();
    let path = fields.take(field(map, "nbt", |tag| {
        codec::string(tag).flat_map(|source| compile_path(decoding, source))
    }));
    let interpret = fields.take(flag(map, "interpret"));
    let plain = fields.take(flag(map, "plain"));
    let separator = fields.take(lenient_optional_field(map, "separator", |tag| {
        decode(decoding, tag)
    }));
    let source = fields.take(legacy_matcher(map, SOURCE_FIELD, &SOURCE_KINDS, |kind| {
        data_source(kind, map)
    }));
    let decoded = fields.finish(|| {
        Some(Contents::Nbt {
            path: Box::new(path?),
            interpret: interpret?,
            plain: plain?,
            separator: separator?.map(Box::new),
            source: source?,
        })
    });
    decoded.flat_map(|contents| match contents {
        Contents::Nbt {
            interpret: true,
            plain: true,
            ..
        } => DataResult::fixed(BOTH_FLAGS),
        other => DataResult::Success(other),
    })
}

fn flag<'a>(map: &'a Compound, name: &str) -> DataResult<'a, bool> {
    lenient_optional_field(map, name, codec::boolean).map(Option::unwrap_or_default)
}

fn compile_path<'a>(decoding: &Decoding, source: String) -> DataResult<'a, NbtPath> {
    match compile(&source, NbtPath::read) {
        Ok(path) => DataResult::Success(path),
        Err(Failure::Thrown(message)) => decoding.throw(message),
        Err(Failure::Syntax(error)) => {
            let text = exception_text(&error);
            DataResult::error(move || format!("Invalid NBT path: {source}: {text}"))
        }
    }
}

fn block_coordinates<'a>(source: String) -> DataResult<'a, DataSource> {
    match compile(&source, |reader| {
        coordinates::parse(reader, CoordinateType::BlockPos)
    }) {
        Ok(coordinates) => DataResult::Success(DataSource::Block(source, coordinates)),
        Err(error) => {
            let text = exception_text(&error);
            DataResult::error(move || format!("Invalid coordinates path: {source}: {text}"))
        }
    }
}

fn data_source<'a>(kind: SourceKind, map: &'a Compound) -> DataResult<'a, DataSource> {
    match kind {
        SourceKind::Entity => field(map, "entity", pattern).map(DataSource::Entity),
        SourceKind::Block => field(map, "block", |tag| {
            codec::string(tag).flat_map(block_coordinates)
        }),
        SourceKind::Storage => field(map, "storage", identifier).map(DataSource::Storage),
    }
}
