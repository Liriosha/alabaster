use calcite_math::{cos_from_sin, hypot, sin};

pub type Quaternion = [f32; 4];
type Matrix3 = [[f32; 3]; 3];

const IDENTITY: Quaternion = [0.0, 0.0, 0.0, 1.0];
const JACOBI_STEPS: usize = 5;
const TINY: f32 = 1.0e-6;
const TINY_SQUARE: f64 = 1.0e-6;
const X: usize = 0;
const Y: usize = 1;
const Z: usize = 2;
const TAU: f32 = std::f32::consts::TAU;

pub struct Decomposed {
    pub translation: [f32; 3],
    pub left_rotation: Quaternion,
    pub scale: [f32; 3],
    pub right_rotation: Quaternion,
}

fn float_sin(angle: f32) -> f32 {
    sin(f64::from(angle)) as f32
}

fn inverse_root(value: f32) -> f32 {
    1.0 / value.sqrt()
}

pub fn normalized([x, y, z, w]: Quaternion) -> Quaternion {
    let scale = inverse_root(x * x + (y * y + (z * z + w * w)));
    [x * scale, y * scale, z * scale, w * scale]
}

pub fn from_axis_angle(angle: f32, [x, y, z]: [f32; 3]) -> Quaternion {
    let turned = if angle < 0.0 {
        TAU + angle % TAU
    } else {
        angle
    } % TAU;
    let half = turned * 0.5;
    let sin = float_sin(half);
    [x * sin, y * sin, z * sin, cos_from_sin(sin, half)]
}

fn multiplied([x, y, z, w]: Quaternion, [qx, qy, qz, qw]: Quaternion) -> Quaternion {
    [
        w * qx + (x * qw + (y * qz + -z * qy)),
        w * qy + (-x * qz + (y * qw + z * qx)),
        w * qz + (x * qy + (-y * qx + z * qw)),
        w * qw + (-x * qx + (-y * qy + -z * qz)),
    ]
}

fn product(left: &Matrix3, right: &Matrix3) -> Matrix3 {
    let mut result = [[0.0; 3]; 3];
    for column in 0..3 {
        for row in 0..3 {
            result[column][row] = left[0][row] * right[column][0]
                + (left[1][row] * right[column][1] + left[2][row] * right[column][2]);
        }
    }
    result
}

fn transposed(matrix: &Matrix3) -> Matrix3 {
    let mut result = [[0.0; 3]; 3];
    for column in 0..3 {
        for row in 0..3 {
            result[column][row] = matrix[row][column];
        }
    }
    result
}

fn rotated(matrix: &Matrix3, [x, y, z, w]: Quaternion) -> Matrix3 {
    let (w2, x2, y2, z2) = (w * w, x * x, y * y, z * z);
    let double = |value: f32| value + value;
    let (zw, xy, xz, yw, yz, xw) = (
        double(z * w),
        double(x * y),
        double(x * z),
        double(y * w),
        double(y * z),
        double(x * w),
    );
    let rotation = [
        [w2 + x2 - z2 - y2, xy + zw, xz - yw],
        [xy - zw, y2 - z2 + w2 - x2, yz + xw],
        [yw + xz, yz - xw, z2 - y2 - x2 + w2],
    ];
    let mut result = [[0.0; 3]; 3];
    for column in 0..3 {
        for row in 0..3 {
            result[column][row] = matrix[0][row] * rotation[column][0]
                + matrix[1][row] * rotation[column][1]
                + matrix[2][row] * rotation[column][2];
        }
    }
    result
}

#[derive(Clone, Copy)]
struct Givens {
    sin_half: f32,
    cos_half: f32,
}

impl Givens {
    fn from_unnormalized(sin_half: f32, cos_half: f32) -> Givens {
        let scale = inverse_root(sin_half * sin_half + cos_half * cos_half);
        Givens {
            sin_half: scale * sin_half,
            cos_half: scale * cos_half,
        }
    }

    fn eighth_turn() -> Givens {
        let half = std::f32::consts::FRAC_PI_4 / 2.0;
        let sin_half = float_sin(half);
        Givens {
            sin_half,
            cos_half: cos_from_sin(sin_half, half),
        }
    }

    fn inverse(self) -> Givens {
        Givens {
            sin_half: -self.sin_half,
            cos_half: self.cos_half,
        }
    }

    fn quaternion(self, axis: usize) -> Quaternion {
        let mut quaternion = [0.0, 0.0, 0.0, self.cos_half];
        quaternion[axis] = self.sin_half;
        quaternion
    }

    fn matrix(self, axis: usize) -> Matrix3 {
        let cos = self.cos_half * self.cos_half - self.sin_half * self.sin_half;
        let sin = 2.0 * self.sin_half * self.cos_half;
        let (next, last) = ((axis + 1) % 3, (axis + 2) % 3);
        let mut matrix = [[0.0; 3]; 3];
        matrix[axis][axis] = 1.0;
        matrix[next][next] = cos;
        matrix[last][last] = cos;
        matrix[next][last] = sin;
        matrix[last][next] = -sin;
        matrix
    }
}

fn approximate_givens(a11: f32, a12: f32, a22: f32) -> Givens {
    let limit = 3.0 + 2.0 * 2.0_f32.sqrt();
    let cos_half = 2.0 * (a11 - a22);
    if limit * a12 * a12 < cos_half * cos_half {
        Givens::from_unnormalized(a12, cos_half)
    } else {
        Givens::eighth_turn()
    }
}

fn qr_givens(a1: f32, a2: f32) -> Givens {
    let length = hypot(f64::from(a1), f64::from(a2)) as f32;
    let sin_half = if length > TINY { a2 } else { 0.0 };
    let cos_half = a1.abs() + if length > TINY { length } else { TINY };
    if a1 < 0.0 {
        Givens::from_unnormalized(cos_half, sin_half)
    } else {
        Givens::from_unnormalized(sin_half, cos_half)
    }
}

fn jacobi_turn(matrix: &mut Matrix3, total: &mut Quaternion, givens: Givens, axis: usize) {
    *total = multiplied(*total, givens.quaternion(axis));
    let turn = givens.matrix(axis);
    *matrix = product(&transposed(&turn), &product(matrix, &turn));
}

fn off_diagonal(matrix: &Matrix3, a: usize, b: usize) -> bool {
    matrix[a][b] * matrix[a][b] + matrix[b][a] * matrix[b][a] > TINY
}

fn jacobi_step(matrix: &mut Matrix3, total: &mut Quaternion) {
    if off_diagonal(matrix, X, Y) {
        let givens = approximate_givens(
            matrix[X][X],
            0.5 * (matrix[X][Y] + matrix[Y][X]),
            matrix[Y][Y],
        );
        jacobi_turn(matrix, total, givens, Z);
    }
    if off_diagonal(matrix, X, Z) {
        let givens = approximate_givens(
            matrix[X][X],
            0.5 * (matrix[X][Z] + matrix[Z][X]),
            matrix[Z][Z],
        )
        .inverse();
        jacobi_turn(matrix, total, givens, Y);
    }
    if off_diagonal(matrix, Y, Z) {
        let givens = approximate_givens(
            matrix[Y][Y],
            0.5 * (matrix[Y][Z] + matrix[Z][Y]),
            matrix[Z][Z],
        );
        jacobi_turn(matrix, total, givens, X);
    }
}

fn qr_turn(matrix: &mut Matrix3, total: &mut Quaternion, givens: Givens, axis: usize) {
    *total = multiplied(*total, givens.quaternion(axis));
    *matrix = product(&transposed(&givens.matrix(axis)), matrix);
}

pub fn decompose(rows: &[f32; 16]) -> Decomposed {
    let cell = |column: usize, row: usize| rows[row * 4 + column];
    let factor = 1.0 / cell(3, 3);
    let mut input = [[0.0; 3]; 3];
    for column in 0..3 {
        for row in 0..3 {
            input[column][row] = cell(column, row) * factor;
        }
    }
    let mut squared = product(&transposed(&input), &input);
    let mut right = IDENTITY;
    for _ in 0..JACOBI_STEPS {
        jacobi_step(&mut squared, &mut right);
    }
    let right = normalized(right);
    let no_x = f64::from(squared[X][X]) < TINY_SQUARE;
    let no_y = f64::from(squared[Y][Y]) < TINY_SQUARE;
    let mut rest = rotated(&input, right);
    let mut left = IDENTITY;
    let givens = if no_x {
        qr_givens(rest[Y][Y], -rest[Y][X])
    } else {
        qr_givens(rest[X][X], rest[X][Y])
    };
    qr_turn(&mut rest, &mut left, givens, Z);
    let givens = if no_x {
        qr_givens(rest[Z][Z], -rest[Z][X])
    } else {
        qr_givens(rest[X][X], rest[X][Z])
    };
    qr_turn(&mut rest, &mut left, givens.inverse(), Y);
    let givens = if no_y {
        qr_givens(rest[Z][Z], -rest[Z][Y])
    } else {
        qr_givens(rest[Y][Y], rest[Y][Z])
    };
    qr_turn(&mut rest, &mut left, givens, X);
    let [x, y, z, w] = right;
    Decomposed {
        translation: [
            cell(3, 0) * factor,
            cell(3, 1) * factor,
            cell(3, 2) * factor,
        ],
        left_rotation: left,
        scale: [rest[X][X], rest[Y][Y], rest[Z][Z]],
        right_rotation: [-x, -y, -z, w],
    }
}
