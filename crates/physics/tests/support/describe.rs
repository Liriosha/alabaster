use calcite_physics::VoxelShape;

pub fn hex(value: f64) -> String {
    format!("{:x}", value.to_bits())
}

pub fn vec(value: [f64; 3]) -> String {
    format!("{},{},{}", hex(value[0]), hex(value[1]), hex(value[2]))
}

pub fn describe(shape: &VoxelShape) -> String {
    let mut text = String::from(if shape.is_cube() { "cube" } else { "array" });
    text.push_str(&format!(" e={}", shape.is_empty()));
    for axis in 0..3 {
        let coords: Vec<String> = shape.coords(axis).map(hex).collect();
        text.push_str(&format!(
            " {}{}={} n={},{},{}",
            ["x", "y", "z"][axis],
            if shape.is_point_range(axis) { "r" } else { "" },
            coords.join(","),
            shape.size(axis),
            shape.first_full(axis),
            shape.last_full(axis)
        ));
    }
    text.push_str(" full=");
    for x in 0..shape.size(0) {
        for y in 0..shape.size(1) {
            for z in 0..shape.size(2) {
                text.push(if shape.is_full_wide([x, y, z]) {
                    '1'
                } else {
                    '0'
                });
            }
        }
    }
    let boxes: Vec<String> = shape
        .boxes()
        .map(|part| format!("{},{}", vec(part.min), vec(part.max)))
        .collect();
    text.push_str(&format!(" boxes={}", boxes.join(";")));
    if !shape.is_empty() {
        let bounds = shape.bounds();
        text.push_str(&format!(" bounds={},{}", vec(bounds.min), vec(bounds.max)));
    }
    text
}
