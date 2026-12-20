use calcite_data::Direction;
use calcite_random::RandomSource;

pub use calcite_random::shuffle;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BoundingBox {
    pub min_x: i32,
    pub min_y: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_y: i32,
    pub max_z: i32,
}

impl BoundingBox {
    pub fn infinite() -> BoundingBox {
        BoundingBox::new(i32::MIN, i32::MIN, i32::MIN, i32::MAX, i32::MAX, i32::MAX)
    }

    pub fn new(
        min_x: i32,
        min_y: i32,
        min_z: i32,
        max_x: i32,
        max_y: i32,
        max_z: i32,
    ) -> BoundingBox {
        BoundingBox {
            min_x: min_x.min(max_x),
            min_y: min_y.min(max_y),
            min_z: min_z.min(max_z),
            max_x: min_x.max(max_x),
            max_y: min_y.max(max_y),
            max_z: min_z.max(max_z),
        }
    }

    pub fn at([x, y, z]: [i32; 3]) -> BoundingBox {
        BoundingBox::new(x, y, z, x, y, z)
    }

    pub fn from_corners([ax, ay, az]: [i32; 3], [bx, by, bz]: [i32; 3]) -> BoundingBox {
        BoundingBox::new(
            ax.min(bx),
            ay.min(by),
            az.min(bz),
            ax.max(bx),
            ay.max(by),
            az.max(bz),
        )
    }

    pub fn orient_box(
        [foot_x, foot_y, foot_z]: [i32; 3],
        [off_x, off_y, off_z]: [i32; 3],
        [width, height, depth]: [i32; 3],
        direction: Direction,
    ) -> BoundingBox {
        match direction {
            Direction::North => BoundingBox::new(
                foot_x + off_x,
                foot_y + off_y,
                foot_z - depth + 1 + off_z,
                foot_x + width - 1 + off_x,
                foot_y + height - 1 + off_y,
                foot_z + off_z,
            ),
            Direction::West => BoundingBox::new(
                foot_x - depth + 1 + off_z,
                foot_y + off_y,
                foot_z + off_x,
                foot_x + off_z,
                foot_y + height - 1 + off_y,
                foot_z + width - 1 + off_x,
            ),
            Direction::East => BoundingBox::new(
                foot_x + off_z,
                foot_y + off_y,
                foot_z + off_x,
                foot_x + depth - 1 + off_z,
                foot_y + height - 1 + off_y,
                foot_z + width - 1 + off_x,
            ),
            _ => BoundingBox::new(
                foot_x + off_x,
                foot_y + off_y,
                foot_z + off_z,
                foot_x + width - 1 + off_x,
                foot_y + height - 1 + off_y,
                foot_z + depth - 1 + off_z,
            ),
        }
    }

    pub fn piece_box(
        [x, y, z]: [i32; 3],
        direction: Direction,
        [width, height, depth]: [i32; 3],
    ) -> BoundingBox {
        if direction.axis() == 2 {
            BoundingBox::new(x, y, z, x + width - 1, y + height - 1, z + depth - 1)
        } else {
            BoundingBox::new(x, y, z, x + depth - 1, y + height - 1, z + width - 1)
        }
    }

    pub fn intersects(&self, other: &BoundingBox) -> bool {
        self.max_x >= other.min_x
            && self.min_x <= other.max_x
            && self.max_z >= other.min_z
            && self.min_z <= other.max_z
            && self.max_y >= other.min_y
            && self.min_y <= other.max_y
    }

    pub fn intersects_xz(&self, min_x: i32, min_z: i32, max_x: i32, max_z: i32) -> bool {
        self.max_x >= min_x && self.min_x <= max_x && self.max_z >= min_z && self.min_z <= max_z
    }

    pub fn encapsulate(&mut self, other: &BoundingBox) {
        self.min_x = self.min_x.min(other.min_x);
        self.min_y = self.min_y.min(other.min_y);
        self.min_z = self.min_z.min(other.min_z);
        self.max_x = self.max_x.max(other.max_x);
        self.max_y = self.max_y.max(other.max_y);
        self.max_z = self.max_z.max(other.max_z);
    }

    pub fn encapsulating<'a>(
        boxes: impl IntoIterator<Item = &'a BoundingBox>,
    ) -> Option<BoundingBox> {
        let mut boxes = boxes.into_iter();
        let mut result = *boxes.next()?;
        for other in boxes {
            result.encapsulate(other);
        }
        Some(result)
    }

    pub fn move_by(&mut self, dx: i32, dy: i32, dz: i32) {
        self.min_x += dx;
        self.min_y += dy;
        self.min_z += dz;
        self.max_x += dx;
        self.max_y += dy;
        self.max_z += dz;
    }

    pub fn moved(&self, dx: i32, dy: i32, dz: i32) -> BoundingBox {
        let mut moved = *self;
        moved.move_by(dx, dy, dz);
        moved
    }

    pub fn inflated_by(&self, amount: i32) -> BoundingBox {
        BoundingBox::new(
            self.min_x - amount,
            self.min_y - amount,
            self.min_z - amount,
            self.max_x + amount,
            self.max_y + amount,
            self.max_z + amount,
        )
    }

    pub fn is_inside(&self, [x, y, z]: [i32; 3]) -> bool {
        x >= self.min_x
            && x <= self.max_x
            && z >= self.min_z
            && z <= self.max_z
            && y >= self.min_y
            && y <= self.max_y
    }

    pub fn x_span(&self) -> i32 {
        self.max_x - self.min_x + 1
    }

    pub fn y_span(&self) -> i32 {
        self.max_y - self.min_y + 1
    }

    pub fn z_span(&self) -> i32 {
        self.max_z - self.min_z + 1
    }

    pub fn center(&self) -> [i32; 3] {
        [
            self.min_x + (self.max_x - self.min_x + 1) / 2,
            self.min_y + (self.max_y - self.min_y + 1) / 2,
            self.min_z + (self.max_z - self.min_z + 1) / 2,
        ]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rotation {
    None,
    Clockwise90,
    Clockwise180,
    CounterClockwise90,
}

impl Rotation {
    pub const ALL: [Rotation; 4] = [
        Rotation::None,
        Rotation::Clockwise90,
        Rotation::Clockwise180,
        Rotation::CounterClockwise90,
    ];

    pub fn random(random: &mut impl RandomSource) -> Rotation {
        Rotation::ALL[random.next_int_bounded(4) as usize]
    }

    pub fn shuffled(random: &mut impl RandomSource) -> [Rotation; 4] {
        let mut rotations = Rotation::ALL;
        shuffle(&mut rotations, random);
        rotations
    }

    pub fn name(self) -> &'static str {
        match self {
            Rotation::None => "none",
            Rotation::Clockwise90 => "clockwise_90",
            Rotation::Clockwise180 => "180",
            Rotation::CounterClockwise90 => "counterclockwise_90",
        }
    }

    pub fn rotate(self, direction: Direction) -> Direction {
        match self {
            _ if !direction.is_horizontal() => direction,
            Rotation::None => direction,
            Rotation::Clockwise90 => direction.clockwise(),
            Rotation::Clockwise180 => direction.opposite(),
            Rotation::CounterClockwise90 => direction.counter_clockwise(),
        }
    }

    pub fn then(self, other: Rotation) -> Rotation {
        Rotation::ALL[(self as usize + other as usize) % 4]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mirror {
    None,
    LeftRight,
    FrontBack,
}

pub fn transform(
    [x, y, z]: [i32; 3],
    mirror: Mirror,
    rotation: Rotation,
    [pivot_x, _, pivot_z]: [i32; 3],
) -> [i32; 3] {
    let (x, z) = match mirror {
        Mirror::LeftRight => (x, -z),
        Mirror::FrontBack => (-x, z),
        Mirror::None => (x, z),
    };
    match rotation {
        Rotation::CounterClockwise90 => [pivot_x - pivot_z + z, y, pivot_x + pivot_z - x],
        Rotation::Clockwise90 => [pivot_x + pivot_z - z, y, pivot_z - pivot_x + x],
        Rotation::Clockwise180 => [pivot_x + pivot_x - x, y, pivot_z + pivot_z - z],
        Rotation::None => [x, y, z],
    }
}

pub fn template_box(
    position: [i32; 3],
    rotation: Rotation,
    pivot: [i32; 3],
    mirror: Mirror,
    size: [i32; 3],
) -> BoundingBox {
    let corner = transform([0; 3], mirror, rotation, pivot);
    let far = transform(
        [size[0] - 1, size[1] - 1, size[2] - 1],
        mirror,
        rotation,
        pivot,
    );
    BoundingBox::from_corners(corner, far).moved(position[0], position[1], position[2])
}

pub fn offset([x, y, z]: [i32; 3], [dx, dy, dz]: [i32; 3]) -> [i32; 3] {
    [x + dx, y + dy, z + dz]
}

pub fn rotated_size([x, y, z]: [i32; 3], rotation: Rotation) -> [i32; 3] {
    match rotation {
        Rotation::Clockwise90 | Rotation::CounterClockwise90 => [z, y, x],
        Rotation::None | Rotation::Clockwise180 => [x, y, z],
    }
}

pub fn zero_position(
    [x, y, z]: [i32; 3],
    mirror: Mirror,
    rotation: Rotation,
    [size_x, _, size_z]: [i32; 3],
) -> [i32; 3] {
    let (size_x, size_z) = (size_x - 1, size_z - 1);
    let mirror_x = if mirror == Mirror::FrontBack {
        size_x
    } else {
        0
    };
    let mirror_z = if mirror == Mirror::LeftRight {
        size_z
    } else {
        0
    };
    let [dx, dz] = match rotation {
        Rotation::CounterClockwise90 => [mirror_z, size_x - mirror_x],
        Rotation::Clockwise90 => [size_z - mirror_z, mirror_x],
        Rotation::Clockwise180 => [size_x - mirror_x, size_z - mirror_z],
        Rotation::None => [mirror_x, mirror_z],
    };
    [x + dx, y, z + dz]
}
