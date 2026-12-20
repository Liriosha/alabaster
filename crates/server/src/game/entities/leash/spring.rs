use calcite_java::mth;

use super::Holder;

const ENTITY_POINTS: [[f64; 3]; 1] = [[0.0, 0.5, 0.5]];
const HOLDER_POINTS: [[f64; 3]; 1] = [[0.0, 0.5, 0.0]];
const QUAD_POINTS: [[f64; 3]; 4] = [
    [-0.5, 0.5, 0.5],
    [-0.5, 0.5, -0.5],
    [0.5, 0.5, -0.5],
    [0.5, 0.5, 0.5],
];
const QUAD_SHARE: f64 = 0.25;
const SINGLE_SHARE: f64 = 1.0;
const AXIS_ELASTICITY: [f64; 3] = [0.8, 0.2, 0.8];
const SAME_DIRECTION_DAMPING: f32 = 0.3;
const STIFFNESS: f64 = 0.11;
const TORSIONAL_ELASTICITY: f64 = 10.0;
const NORMALIZE_EPSILON: f32 = 1.0e-5;

pub struct Pull {
    pub impulse: [f64; 3],
    pub spin: f64,
}

pub fn elastic_pull(
    entity: &Holder,
    known: [f64; 3],
    holder: &Holder,
    (slack, quad): (f64, bool),
) -> Option<Pull> {
    let (entity_points, holder_points, share): (&[[f64; 3]], &[[f64; 3]], f64) = if quad {
        (&QUAD_POINTS, &QUAD_POINTS, QUAD_SHARE)
    } else {
        (&ENTITY_POINTS, &HOLDER_POINTS, SINGLE_SHARE)
    };
    let wrenches: Vec<([f64; 3], f64)> = entity_points
        .iter()
        .zip(holder_points)
        .filter_map(|(entity_point, holder_point)| {
            spring(entity, holder, [*entity_point, *holder_point], slack)
        })
        .collect();
    if wrenches.is_empty() {
        return None;
    }
    let mut force = [0.0; 3];
    let mut torque = 0.0;
    for (pull, turn) in wrenches {
        force = add(force, pull);
        torque += turn;
    }
    let force = scale(force, share);
    let torque = torque * share;
    let relative = [0, 1, 2].map(|axis| holder.movement[axis] - known[axis]);
    let impulse =
        [0, 1, 2].map(|axis| force[axis] * AXIS_ELASTICITY[axis] + relative[axis] * STIFFNESS);
    Some(Pull {
        impulse,
        spin: TORSIONAL_ELASTICITY * torque,
    })
}

fn spring(
    entity: &Holder,
    holder: &Holder,
    [entity_point, holder_point]: [[f64; 3]; 2],
    slack: f64,
) -> Option<([f64; 3], f64)> {
    let lever = attach_vector(entity_point, entity);
    let object = add(entity.position, lever);
    let pivot = add(holder.position, attach_vector(holder_point, holder));
    let distance = length(sub(object, pivot));
    if distance < slack {
        return None;
    }
    let mut displacement = scale(normalize(sub(pivot, object)), distance - slack);
    let torque = lever[2] * displacement[0] - lever[0] * displacement[2];
    let motion = entity.movement;
    if (0..3)
        .map(|axis| motion[axis] * displacement[axis])
        .sum::<f64>()
        >= 0.0
    {
        displacement = scale(displacement, f64::from(SAME_DIRECTION_DAMPING));
    }
    Some((displacement, torque))
}

fn attach_vector(point: [f64; 3], body: &Holder) -> [f64; 3] {
    let width = f64::from(body.size.width);
    let dimensions = [width, f64::from(body.size.height), width];
    let [x, y, z] = [0, 1, 2].map(|axis| point[axis] * dimensions[axis]);
    let radians = -(body.y_rot * mth::DEG_TO_RAD);
    let (cos, sin) = (
        f64::from(mth::cos(f64::from(radians))),
        f64::from(mth::sin(f64::from(radians))),
    );
    [x * cos + z * sin, y, z * cos - x * sin]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f64; 3], by: f64) -> [f64; 3] {
    a.map(|value| value * by)
}

fn length(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn normalize(a: [f64; 3]) -> [f64; 3] {
    let distance = length(a);
    if distance < f64::from(NORMALIZE_EPSILON) {
        [0.0; 3]
    } else {
        a.map(|value| value / distance)
    }
}
