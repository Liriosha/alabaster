use calcite_data::Direction;

use super::super::blocks::Pos;

fn section(relative: f32, sections: i32) -> i32 {
    let pixel = relative * 16.0;
    let size = 16.0 / sections as f32;
    ((pixel / size).floor() as i32).max(0).min(sections - 1)
}

pub fn selectable_slot(
    facing: Direction,
    pos: Pos,
    face: Direction,
    location: [f64; 3],
    rows: i32,
    columns: i32,
) -> Option<usize> {
    if facing != face {
        return None;
    }
    let [x, y, z] = face.relative(pos).map(f64::from);
    let [relative_x, relative_y, relative_z] = [location[0] - x, location[1] - y, location[2] - z];
    let (across, up) = match face {
        Direction::North => ((1.0 - relative_x) as f32, relative_y as f32),
        Direction::South => (relative_x as f32, relative_y as f32),
        Direction::West => (relative_z as f32, relative_y as f32),
        Direction::East => ((1.0 - relative_z) as f32, relative_y as f32),
        Direction::Down | Direction::Up => return None,
    };
    let row = section(1.0 - up, rows);
    let column = section(across, columns);
    usize::try_from(column + row * columns).ok()
}
