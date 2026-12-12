use calcite_brigadier::StringReader;
use calcite_world::HeightmapKind;

use super::super::message::{CommandError, failure_at, string};
use super::super::source::Anchor;

const INVALID_ANCHOR: &str = "argument.anchor.invalid";
const INVALID_SWIZZLE: &str = "arguments.swizzle.invalid";
const INVALID_ENUM: &str = "argument.enum.invalid";
pub const ANCHORS: [(&str, Anchor); 2] = [("feet", Anchor::Feet), ("eyes", Anchor::Eyes)];
const AXES: [char; 3] = ['x', 'y', 'z'];
const INVALID_SWING_ANIMATION: &str = "argument.swing_animation.invalid";
pub const SWING_ANIMATIONS: [&str; 3] = ["none", "whack", "stab"];

pub fn parse_anchor(reader: &mut StringReader) -> Result<Anchor, CommandError> {
    let start = reader.cursor();
    let name = reader.read_unquoted_string().to_owned();
    match ANCHORS.iter().find(|(known, _)| *known == name) {
        Some(&(_, anchor)) => Ok(anchor),
        None => {
            reader.set_cursor(start);
            Err(failure_at(INVALID_ANCHOR, vec![string(&name)], reader))
        }
    }
}

pub fn parse_swizzle(reader: &mut StringReader) -> Result<[bool; 3], CommandError> {
    let mut axes = [false; 3];
    while let Some(c) = reader.peek().filter(|&c| c != ' ') {
        reader.skip();
        match AXES.iter().position(|&axis| axis == c) {
            Some(axis) if !axes[axis] => axes[axis] = true,
            _ => return Err(failure_at(INVALID_SWIZZLE, Vec::new(), reader)),
        }
    }
    Ok(axes)
}

pub const TEMPLATE_ROTATIONS: [&str; 4] = ["none", "clockwise_90", "180", "counterclockwise_90"];
pub const TEMPLATE_MIRRORS: [&str; 3] = ["none", "left_right", "front_back"];

pub fn parse_named(reader: &mut StringReader, names: &[&str]) -> Result<usize, CommandError> {
    let name = reader.read_unquoted_string().to_owned();
    names
        .iter()
        .position(|known| *known == name)
        .ok_or_else(|| failure_at(INVALID_ENUM, vec![string(&name)], reader))
}

pub fn parse_swing_animation(reader: &mut StringReader) -> Result<usize, CommandError> {
    let name = reader.read_unquoted_string().to_owned();
    SWING_ANIMATIONS
        .iter()
        .position(|known| *known == name)
        .ok_or_else(|| failure_at(INVALID_SWING_ANIMATION, vec![string(&name)], reader))
}

pub fn heightmap_name(kind: HeightmapKind) -> String {
    kind.key().to_ascii_lowercase()
}

pub fn parse_heightmap(reader: &mut StringReader) -> Result<HeightmapKind, CommandError> {
    let name = reader.read_unquoted_string().to_owned();
    HeightmapKind::ALL
        .into_iter()
        .find(|&kind| heightmap_name(kind) == name)
        .ok_or_else(|| failure_at(INVALID_ENUM, vec![string(&name)], reader))
}
