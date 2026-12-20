use calcite_data::Direction;
use calcite_random::{LegacyRandom, RandomSource};

use crate::geometry::{BoundingBox, shuffle};
use crate::place::frame::Frame;
use crate::random::set_large_feature_seed;

const GRID_SIZE: usize = 75;
const SPECIAL_INDEX: i32 = 75;
const ROOF_INDEX: i32 = 1003;
const LEFT_WING_INDEX: i32 = 1001;
const RIGHT_WING_INDEX: i32 = 1002;
const CLOSE_ATTEMPTS: i32 = 5;
const CLOSES: i32 = 2;
const DOWN: usize = 0;
const UP: usize = 1;
const NORTH: usize = 2;
const SOUTH: usize = 3;
const WEST: usize = 4;
const EAST: usize = 5;

pub struct Room {
    pub index: i32,
    pub connections: [Option<usize>; 6],
    pub opening: [bool; 6],
    claimed: bool,
    source: bool,
    scan: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChildKind {
    Entry,
    Core,
    DoubleXy,
    DoubleYz,
    DoubleZ,
    DoubleX,
    DoubleY,
    SimpleTop,
    Simple { design: i32 },
    Wing { design: i32 },
    Penthouse,
}

pub struct Child {
    pub kind: ChildKind,
    pub room: usize,
    pub frame: Frame,
}

pub struct Layout {
    pub rooms: Vec<Room>,
    pub children: Vec<Child>,
}

fn room_index(x: i32, y: i32, z: i32) -> i32 {
    y * 25 + z * 5 + x
}

fn opposite(face: usize) -> usize {
    face ^ 1
}

impl Layout {
    fn add(&mut self, index: i32) -> usize {
        self.rooms.push(Room {
            index,
            connections: [None; 6],
            opening: [false; 6],
            claimed: false,
            source: false,
            scan: 0,
        });
        self.rooms.len() - 1
    }

    fn connect(&mut self, room: usize, face: usize, other: usize) {
        self.rooms[room].connections[face] = Some(other);
        self.rooms[other].connections[opposite(face)] = Some(room);
    }

    pub fn link(&self, room: usize, face: usize) -> usize {
        self.rooms[room].connections[face].expect("the room has a neighbour on that side")
    }

    fn find_source(&mut self, room: usize, scan: i32) -> bool {
        if self.rooms[room].source {
            return true;
        }
        self.rooms[room].scan = scan;
        for face in 0..6 {
            if let Some(other) = self.rooms[room].connections[face]
                && self.rooms[room].opening[face]
                && self.rooms[other].scan != scan
                && self.find_source(other, scan)
            {
                return true;
            }
        }
        false
    }

    fn claim(&mut self, room: usize) {
        self.rooms[room].claimed = true;
    }

    fn open(&self, room: usize, face: usize) -> bool {
        self.rooms[room].opening[face]
    }

    fn free(&self, room: usize, face: usize) -> bool {
        self.open(room, face) && !self.rooms[self.link(room, face)].claimed
    }

    fn graph(&mut self, random: &mut LegacyRandom) -> (Vec<usize>, usize, usize) {
        let mut grid = [None; GRID_SIZE];
        for (y, xs, zs) in [(0, 0..5, 0..4), (1, 0..5, 0..4), (2, 1..4, 0..2)] {
            for x in xs {
                for z in zs.clone() {
                    let index = room_index(x, y, z);
                    grid[index as usize] = Some(self.add(index));
                }
            }
        }
        let source = grid[room_index(2, 0, 0) as usize].expect("the source room exists");
        for x in 0..5 {
            for z in 0..5 {
                for y in 0..3 {
                    let Some(room) = grid[room_index(x, y, z) as usize] else {
                        continue;
                    };
                    for direction in Direction::ALL {
                        let [dx, dy, dz] = direction.offset();
                        let [nx, ny, nz] = [x + dx, y + dy, z + dz];
                        if !(0..5).contains(&nx) || !(0..5).contains(&nz) || !(0..3).contains(&ny) {
                            continue;
                        }
                        if let Some(neighbour) = grid[room_index(nx, ny, nz) as usize] {
                            let face = if nz == z {
                                direction
                            } else {
                                direction.opposite()
                            };
                            self.connect(room, face as usize, neighbour);
                        }
                    }
                }
            }
        }
        let roof = self.add(ROOF_INDEX);
        let left = self.add(LEFT_WING_INDEX);
        let right = self.add(RIGHT_WING_INDEX);
        let at = |x, y, z| grid[room_index(x, y, z) as usize].expect("the connecting room exists");
        self.connect(at(2, 2, 0), UP, roof);
        self.connect(at(0, 1, 0), SOUTH, left);
        self.connect(at(4, 1, 0), SOUTH, right);
        for special in [roof, left, right] {
            self.claim(special);
        }
        self.rooms[source].source = true;
        let core = grid[room_index(random.next_int_bounded(4), 0, 2) as usize]
            .expect("the core room exists");
        let east = self.link(core, EAST);
        let north = self.link(core, NORTH);
        let east_north = self.link(east, NORTH);
        for room in [
            core,
            east,
            north,
            east_north,
            self.link(core, UP),
            self.link(east, UP),
            self.link(north, UP),
            self.link(east_north, UP),
        ] {
            self.claim(room);
        }
        let mut order: Vec<usize> = grid.iter().flatten().copied().collect();
        for &room in order.iter().chain([&roof]) {
            let connections = self.rooms[room].connections;
            self.rooms[room].opening = connections.map(|connection| connection.is_some());
        }
        shuffle(&mut order, random);
        let mut scan = 1;
        for &room in &order {
            let (mut closed, mut attempts) = (0, 0);
            while closed < CLOSES && attempts < CLOSE_ATTEMPTS {
                attempts += 1;
                let face = random.next_int_bounded(6) as usize;
                if !self.open(room, face) {
                    continue;
                }
                let other = self.link(room, face);
                self.rooms[room].opening[face] = false;
                self.rooms[other].opening[opposite(face)] = false;
                let mut connected = self.find_source(room, scan);
                scan += 1;
                if connected {
                    connected = self.find_source(other, scan);
                    scan += 1;
                }
                if connected {
                    closed += 1;
                } else {
                    self.rooms[room].opening[face] = true;
                    self.rooms[other].opening[opposite(face)] = true;
                }
            }
        }
        order.extend([roof, left, right]);
        (order, source, core)
    }

    fn fit(&mut self, room: usize, random: &mut LegacyRandom) -> (ChildKind, usize) {
        if self.free(room, EAST) && self.free(room, UP) {
            let east = self.link(room, EAST);
            if self.free(east, UP) {
                let up = self.link(room, UP);
                let east_up = self.link(east, UP);
                for each in [room, east, up, east_up] {
                    self.claim(each);
                }
                return (ChildKind::DoubleXy, room);
            }
        }
        if self.free(room, NORTH) && self.free(room, UP) {
            let north = self.link(room, NORTH);
            if self.free(north, UP) {
                let up = self.link(room, UP);
                let north_up = self.link(north, UP);
                for each in [room, north, up, north_up] {
                    self.claim(each);
                }
                return (ChildKind::DoubleYz, room);
            }
        }
        if self.free(room, NORTH) {
            let north = self.link(room, NORTH);
            self.claim(room);
            self.claim(north);
            return (ChildKind::DoubleZ, room);
        }
        if self.free(room, EAST) {
            let east = self.link(room, EAST);
            self.claim(room);
            self.claim(east);
            return (ChildKind::DoubleX, room);
        }
        if self.free(room, UP) {
            let up = self.link(room, UP);
            self.claim(room);
            self.claim(up);
            return (ChildKind::DoubleY, room);
        }
        self.claim(room);
        let walled = [WEST, EAST, NORTH, SOUTH, UP]
            .iter()
            .all(|&face| !self.open(room, face));
        if walled {
            return (ChildKind::SimpleTop, room);
        }
        (
            ChildKind::Simple {
                design: random.next_int_bounded(3),
            },
            room,
        )
    }
}

fn room_box(direction: Direction, index: i32, [width, height, depth]: [i32; 3]) -> BoundingBox {
    let [room_x, room_z, room_y] = [index % 5, index / 5 % 5, index / 25];
    let bb = BoundingBox::piece_box([0, 0, 0], direction, [width * 8, height * 4, depth * 8]);
    match direction {
        Direction::North => bb.moved(room_x * 8, room_y * 4, -(room_z + depth) * 8 + 1),
        Direction::South => bb.moved(room_x * 8, room_y * 4, room_z * 8),
        Direction::West => bb.moved(-(room_z + depth) * 8 + 1, room_y * 4, room_x * 8),
        _ => bb.moved(room_z * 8, room_y * 4, room_x * 8),
    }
}

fn size(kind: ChildKind) -> [i32; 3] {
    match kind {
        ChildKind::Core => [2, 2, 2],
        ChildKind::DoubleX => [2, 1, 1],
        ChildKind::DoubleXy => [2, 2, 1],
        ChildKind::DoubleY => [1, 2, 1],
        ChildKind::DoubleYz => [1, 2, 2],
        ChildKind::DoubleZ => [1, 1, 2],
        _ => [1, 1, 1],
    }
}

pub fn regenerate(seed: i64, chunk: [i32; 2], building: &Frame) -> Layout {
    let direction = building
        .orientation
        .expect("a monument building has an orientation");
    let mut random = LegacyRandom::new(0);
    set_large_feature_seed(&mut random, seed, chunk);
    random.next_int_bounded(4);
    let mut layout = Layout {
        rooms: Vec::new(),
        children: Vec::new(),
    };
    let (order, source, core) = layout.graph(&mut random);
    layout.claim(source);
    let mut placed = vec![(ChildKind::Entry, source), (ChildKind::Core, core)];
    for room in order {
        if !layout.rooms[room].claimed && layout.rooms[room].index < SPECIAL_INDEX {
            placed.push(layout.fit(room, &mut random));
        }
    }
    let [ox, oy, oz] = building.world_pos(9, 0, 22);
    for (kind, room) in placed {
        let bb = room_box(direction, layout.rooms[room].index, size(kind)).moved(ox, oy, oz);
        layout.children.push(Child {
            kind,
            room,
            frame: Frame::new(bb, Some(direction)),
        });
    }
    let corners = |from: [i32; 3], to: [i32; 3]| {
        BoundingBox::from_corners(
            building.world_pos(from[0], from[1], from[2]),
            building.world_pos(to[0], to[1], to[2]),
        )
    };
    let left_wing = corners([1, 1, 1], [23, 8, 21]);
    let right_wing = corners([34, 1, 1], [56, 8, 21]);
    let penthouse = corners([22, 13, 22], [35, 17, 35]);
    let wing_random = random.next_int();
    for (bb, offset) in [(left_wing, 0), (right_wing, 1)] {
        let design = wing_random.wrapping_add(offset) & 1;
        layout.children.push(Child {
            kind: ChildKind::Wing { design },
            room: 0,
            frame: Frame::new(bb, Some(direction)),
        });
    }
    layout.children.push(Child {
        kind: ChildKind::Penthouse,
        room: 0,
        frame: Frame::new(penthouse, Some(direction)),
    });
    layout
}

pub const FACE_DOWN: usize = DOWN;
pub const FACE_UP: usize = UP;
pub const FACE_NORTH: usize = NORTH;
pub const FACE_SOUTH: usize = SOUTH;
pub const FACE_WEST: usize = WEST;
pub const FACE_EAST: usize = EAST;
