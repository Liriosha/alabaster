use calcite_data::Direction;
use calcite_random::{LegacyRandom, RandomSource};

use crate::geometry::{HORIZONTAL, Mirror, Rotation};
use crate::kind::PieceKind;
use crate::legacy::mansion::grid::{
    CORRIDOR, ENTRANCE, MansionGrid, ROOM, ROOM_1X1, ROOM_1X2, ROOM_2X2, ROOM_CORRIDOR_FLAG,
    ROOM_DOOR_FLAG, ROOM_ID_MASK, ROOM_ORIGIN_FLAG, ROOM_STAIRS_FLAG, ROOM_TYPE_MASK, START_ROOM,
    SimpleGrid, is_house, step,
};
use crate::legacy::mansion::rooms::{Floor, floors};
use crate::piece::{Piece, TemplatePiece};
use calcite_worldgen::template::template_id;

pub const PREFIX: &str = "minecraft:woodland_mansion/";

pub(super) fn relative([x, y, z]: [i32; 3], direction: Direction, distance: i32) -> [i32; 3] {
    let [dx, dy, dz] = direction.offset();
    [x + dx * distance, y + dy * distance, z + dz * distance]
}

fn above([x, y, z]: [i32; 3], distance: i32) -> [i32; 3] {
    [x, y + distance, z]
}

fn rotate_pos([x, y, z]: [i32; 3], rotation: Rotation) -> [i32; 3] {
    match rotation {
        Rotation::Clockwise90 => [-z, y, x],
        Rotation::Clockwise180 => [-x, y, -z],
        Rotation::CounterClockwise90 => [z, y, -x],
        Rotation::None => [x, y, z],
    }
}

pub fn mansion_piece(name: &str, position: [i32; 3], rotation: Rotation, mirror: Mirror) -> Piece {
    let id = template_id(&format!("{PREFIX}{name}"));
    let mut piece = TemplatePiece::new(id, position, rotation, mirror, [0; 3]);
    piece.name = &piece.name[PREFIX.len()..];
    Piece::template(PieceKind::WoodlandMansionPiece, 0, piece)
}

struct Walker {
    position: [i32; 3],
    rotation: Rotation,
    wall: &'static str,
}

pub struct Placer<'r> {
    pub random: &'r mut LegacyRandom,
    pub pieces: Vec<Piece>,
    pub(super) start: [i32; 2],
}

impl Placer<'_> {
    pub(super) fn add(&mut self, name: &str, position: [i32; 3], rotation: Rotation) {
        self.pieces
            .push(mansion_piece(name, position, rotation, Mirror::None));
    }

    pub(super) fn cell(
        &self,
        origin: [i32; 3],
        rotation: Rotation,
        x: i32,
        y: i32,
        east: i32,
    ) -> [i32; 3] {
        let pos = relative(
            origin,
            rotation.rotate(Direction::South),
            8 + (y - self.start[1]) * 8,
        );
        relative(
            pos,
            rotation.rotate(Direction::East),
            east + (x - self.start[0]) * 8,
        )
    }

    fn entrance(&mut self, data: &mut Walker) {
        let west = data.rotation.rotate(Direction::West);
        self.add("entrance", relative(data.position, west, 9), data.rotation);
        data.position = relative(data.position, data.rotation.rotate(Direction::South), 16);
    }

    fn wall_piece(&mut self, data: &mut Walker) {
        self.add(
            data.wall,
            relative(data.position, data.rotation.rotate(Direction::East), 7),
            data.rotation,
        );
        data.position = relative(data.position, data.rotation.rotate(Direction::South), 8);
    }

    fn turn(&mut self, data: &mut Walker) {
        data.position = relative(data.position, data.rotation.rotate(Direction::South), -1);
        self.add("wall_corner", data.position, data.rotation);
        data.position = relative(data.position, data.rotation.rotate(Direction::South), -7);
        data.position = relative(data.position, data.rotation.rotate(Direction::West), -6);
        data.rotation = data.rotation.then(Rotation::Clockwise90);
    }

    fn inner_turn(data: &mut Walker) {
        data.position = relative(data.position, data.rotation.rotate(Direction::South), 6);
        data.position = relative(data.position, data.rotation.rotate(Direction::East), 8);
        data.rotation = data.rotation.then(Rotation::CounterClockwise90);
    }

    fn outer_walls(
        &mut self,
        data: &mut Walker,
        grid: &SimpleGrid,
        [start_x, start_y]: [i32; 2],
        [end_x, end_y]: [i32; 2],
    ) {
        let (mut x, mut y) = (start_x, start_y);
        let mut direction = Direction::South;
        let start_direction = direction;
        loop {
            let [dx, dy] = step(direction);
            let [cx, cy] = step(direction.counter_clockwise());
            if !is_house(grid, x + dx, y + dy) {
                self.turn(data);
                direction = direction.clockwise();
                if x != end_x || y != end_y || start_direction != direction {
                    self.wall_piece(data);
                }
            } else if is_house(grid, x + dx + cx, y + dy + cy) {
                Self::inner_turn(data);
                x += dx;
                y += dy;
                direction = direction.counter_clockwise();
            } else {
                x += dx;
                y += dy;
                if x != end_x || y != end_y || start_direction != direction {
                    self.wall_piece(data);
                }
            }
            if x == end_x && y == end_y && start_direction == direction {
                break;
            }
        }
    }

    pub fn create(
        random: &mut LegacyRandom,
        origin: [i32; 3],
        rotation: Rotation,
        mansion: &MansionGrid,
    ) -> Vec<Piece> {
        let [ex, ey] = ENTRANCE;
        let mut placer = Placer {
            random,
            pieces: Vec::new(),
            start: [ex + 1, ey + 1],
        };
        let mut first = Walker {
            position: origin,
            rotation,
            wall: "wall_flat",
        };
        placer.entrance(&mut first);
        let mut second = Walker {
            position: above(first.position, 8),
            rotation: first.rotation,
            wall: "wall_window",
        };
        let end = [ex + 1, ey];
        let start = placer.start;
        placer.outer_walls(&mut first, &mansion.base, start, end);
        placer.outer_walls(&mut second, &mansion.base, start, end);
        let third = &mansion.third_floor;
        let mut third_walker = Walker {
            position: above(first.position, 19),
            rotation: first.rotation,
            wall: "wall_window",
        };
        'search: for y in 0..third.height {
            for x in (0..third.width).rev() {
                if is_house(third, x, y) {
                    third_walker.position = relative(
                        third_walker.position,
                        rotation.rotate(Direction::South),
                        8 + (y - start[1]) * 8,
                    );
                    third_walker.position = relative(
                        third_walker.position,
                        rotation.rotate(Direction::East),
                        (x - start[0]) * 8,
                    );
                    placer.wall_piece(&mut third_walker);
                    placer.outer_walls(&mut third_walker, third, [x, y], [x, y]);
                    break 'search;
                }
            }
        }
        placer.roof(above(origin, 16), rotation, &mansion.base, Some(third));
        placer.roof(above(origin, 27), rotation, third, None);
        for (floor_index, floor) in floors().iter().enumerate() {
            placer.floor(mansion, floor_index, floor, origin, rotation);
        }
        placer.pieces
    }

    fn floor(
        &mut self,
        mansion: &MansionGrid,
        floor_index: usize,
        floor: &Floor,
        origin: [i32; 3],
        rotation: Rotation,
    ) {
        let floor_origin = above(
            origin,
            8 * floor_index as i32 + if floor_index == 2 { 3 } else { 0 },
        );
        let rooms = &mansion.floor_rooms[floor_index];
        let grid = if floor_index == 2 {
            &mansion.third_floor
        } else {
            &mansion.base
        };
        let corridor = |x: i32, y: i32| {
            grid.get(x, y) == CORRIDOR || rooms.get(x, y) & ROOM_CORRIDOR_FLAG == ROOM_CORRIDOR_FLAG
        };
        for y in 0..grid.height {
            for x in 0..grid.width {
                if grid.get(x, y) != CORRIDOR {
                    continue;
                }
                let pos = self.cell(floor_origin, rotation, x, y, 0);
                self.add("corridor_floor", pos, rotation);
                if corridor(x, y - 1) {
                    self.add(
                        "carpet_north",
                        above(relative(pos, rotation.rotate(Direction::East), 1), 1),
                        rotation,
                    );
                }
                if corridor(x + 1, y) {
                    let east = relative(
                        relative(pos, rotation.rotate(Direction::South), 1),
                        rotation.rotate(Direction::East),
                        5,
                    );
                    self.add("carpet_east", above(east, 1), rotation);
                }
                if corridor(x, y + 1) {
                    let south = relative(
                        relative(pos, rotation.rotate(Direction::South), 5),
                        rotation.rotate(Direction::West),
                        1,
                    );
                    self.add(&floor.carpet_south, south, rotation);
                }
                if corridor(x - 1, y) {
                    let west = relative(
                        relative(pos, rotation.rotate(Direction::West), 1),
                        rotation.rotate(Direction::North),
                        1,
                    );
                    self.add(&floor.carpet_west, west, rotation);
                }
            }
        }
        for y in 0..grid.height {
            for x in 0..grid.width {
                let mut third_start = floor_index == 2 && grid.get(x, y) == START_ROOM;
                if grid.get(x, y) != ROOM && !third_start {
                    continue;
                }
                let data = rooms.get(x, y);
                let room_type = data & ROOM_TYPE_MASK;
                let room_id = data & ROOM_ID_MASK;
                third_start = third_start && data & ROOM_CORRIDOR_FLAG == ROOM_CORRIDOR_FLAG;
                let mut doors = Vec::new();
                if data & ROOM_DOOR_FLAG == ROOM_DOOR_FLAG {
                    for direction in HORIZONTAL {
                        let [dx, dy] = step(direction);
                        if grid.get(x + dx, y + dy) == CORRIDOR {
                            doors.push(direction);
                        }
                    }
                }
                let door = if !doors.is_empty() {
                    Some(doors[self.random.next_int_bounded(doors.len() as i32) as usize])
                } else if data & ROOM_ORIGIN_FLAG == ROOM_ORIGIN_FLAG {
                    Some(Direction::Up)
                } else {
                    None
                };
                let room_pos = self.cell(floor_origin, rotation, x, y, -1);
                let wall_or_door = |side: Direction| {
                    if door == Some(side) {
                        floor.indoors_door.as_str()
                    } else {
                        floor.indoors_wall.as_str()
                    }
                };
                if is_house(grid, x - 1, y) && !mansion.is_room_id(x - 1, y, floor_index, room_id) {
                    self.add(wall_or_door(Direction::West), room_pos, rotation);
                }
                if grid.get(x + 1, y) == CORRIDOR && !third_start {
                    let pos = relative(room_pos, rotation.rotate(Direction::East), 8);
                    self.add(wall_or_door(Direction::East), pos, rotation);
                }
                if is_house(grid, x, y + 1) && !mansion.is_room_id(x, y + 1, floor_index, room_id) {
                    let pos = relative(
                        relative(room_pos, rotation.rotate(Direction::South), 7),
                        rotation.rotate(Direction::East),
                        7,
                    );
                    self.add(
                        wall_or_door(Direction::South),
                        pos,
                        rotation.then(Rotation::Clockwise90),
                    );
                }
                if grid.get(x, y - 1) == CORRIDOR && !third_start {
                    let pos = relative(
                        relative(room_pos, rotation.rotate(Direction::North), 1),
                        rotation.rotate(Direction::East),
                        7,
                    );
                    self.add(
                        wall_or_door(Direction::North),
                        pos,
                        rotation.then(Rotation::Clockwise90),
                    );
                }
                match (room_type, door) {
                    (ROOM_1X1, _) => self.room_1x1(room_pos, rotation, door, floor),
                    (ROOM_1X2, Some(door)) => {
                        let direction = mansion.room_direction_1x2(x, y, floor_index, room_id);
                        let stairs = data & ROOM_STAIRS_FLAG == ROOM_STAIRS_FLAG;
                        self.room_1x2(room_pos, rotation, direction, door, floor, stairs);
                    }
                    (ROOM_2X2, Some(Direction::Up)) => {
                        self.room_2x2_secret(room_pos, rotation, floor)
                    }
                    (ROOM_2X2, Some(door)) => {
                        let mut direction = door.clockwise();
                        let [dx, dy] = step(direction);
                        if !mansion.is_room_id(x + dx, y + dy, floor_index, room_id) {
                            direction = direction.opposite();
                        }
                        self.room_2x2(room_pos, rotation, direction, door, floor);
                    }
                    _ => {}
                }
            }
        }
    }

    fn room_1x1(
        &mut self,
        room_pos: [i32; 3],
        rotation: Rotation,
        door: Option<Direction>,
        floor: &Floor,
    ) {
        let mut piece_rotation = Rotation::None;
        let mut name = floor.room_1x1(self.random);
        if door != Some(Direction::East) {
            match door {
                Some(Direction::North) => {
                    piece_rotation = piece_rotation.then(Rotation::CounterClockwise90)
                }
                Some(Direction::West) => {
                    piece_rotation = piece_rotation.then(Rotation::Clockwise180)
                }
                Some(Direction::South) => {
                    piece_rotation = piece_rotation.then(Rotation::Clockwise90)
                }
                _ => name = floor.room_1x1_secret(self.random),
            }
        }
        let zero = match piece_rotation {
            Rotation::CounterClockwise90 => [1, 0, 6],
            Rotation::Clockwise90 => [7, 0, 0],
            Rotation::Clockwise180 => [7, 0, 6],
            Rotation::None => [1, 0, 0],
        };
        let piece_rotation = piece_rotation.then(rotation);
        let [ox, _, oz] = rotate_pos(zero, rotation);
        let pos = [room_pos[0] + ox, room_pos[1], room_pos[2] + oz];
        self.add(&name, pos, piece_rotation);
    }

    fn room_1x2(
        &mut self,
        room_pos: [i32; 3],
        rotation: Rotation,
        direction: Option<Direction>,
        door: Direction,
        floor: &Floor,
        stairs: bool,
    ) {
        use Direction::{East, North, South, Up, West};
        let east = |pos, distance| relative(pos, rotation.rotate(East), distance);
        let south = |pos, distance| relative(pos, rotation.rotate(South), distance);
        let (side, front) = (Some(true), Some(false));
        let (kind, pos, piece_rotation, mirror) = match (door, direction) {
            (East, Some(South)) => (side, east(room_pos, 1), rotation, Mirror::None),
            (East, Some(North)) => (
                side,
                south(east(room_pos, 1), 6),
                rotation,
                Mirror::LeftRight,
            ),
            (West, Some(North)) => (
                side,
                south(east(room_pos, 7), 6),
                rotation.then(Rotation::Clockwise180),
                Mirror::None,
            ),
            (West, Some(South)) => (side, east(room_pos, 7), rotation, Mirror::FrontBack),
            (South, Some(East)) => (
                side,
                east(room_pos, 1),
                rotation.then(Rotation::Clockwise90),
                Mirror::LeftRight,
            ),
            (South, Some(West)) => (
                side,
                east(room_pos, 7),
                rotation.then(Rotation::Clockwise90),
                Mirror::None,
            ),
            (North, Some(West)) => (
                side,
                south(east(room_pos, 7), 6),
                rotation.then(Rotation::Clockwise90),
                Mirror::FrontBack,
            ),
            (North, Some(East)) => (
                side,
                south(east(room_pos, 1), 6),
                rotation.then(Rotation::CounterClockwise90),
                Mirror::None,
            ),
            (South, Some(North)) => (
                front,
                relative(east(room_pos, 1), rotation.rotate(North), 8),
                rotation,
                Mirror::None,
            ),
            (North, Some(South)) => (
                front,
                south(east(room_pos, 7), 14),
                rotation.then(Rotation::Clockwise180),
                Mirror::None,
            ),
            (West, Some(East)) => (
                front,
                east(room_pos, 15),
                rotation.then(Rotation::Clockwise90),
                Mirror::None,
            ),
            (East, Some(West)) => (
                front,
                south(relative(room_pos, rotation.rotate(West), 7), 6),
                rotation.then(Rotation::CounterClockwise90),
                Mirror::None,
            ),
            (Up, Some(East)) => (
                None,
                east(room_pos, 15),
                rotation.then(Rotation::Clockwise90),
                Mirror::None,
            ),
            (Up, Some(South)) => (
                None,
                relative(east(room_pos, 1), rotation.rotate(North), 0),
                rotation,
                Mirror::None,
            ),
            _ => return,
        };
        let name = match kind {
            Some(true) => floor.room_1x2_side(self.random, stairs),
            Some(false) => floor.room_1x2_front(self.random, stairs),
            None => floor.room_1x2_secret(self.random),
        };
        self.pieces
            .push(mansion_piece(&name, pos, piece_rotation, mirror));
    }

    fn room_2x2(
        &mut self,
        room_pos: [i32; 3],
        rotation: Rotation,
        direction: Direction,
        door: Direction,
        floor: &Floor,
    ) {
        use Direction::{East, North, South, West};
        let (east, south, piece_rotation, mirror) = match (door, direction) {
            (East, South) => (-7, 0, rotation, Mirror::None),
            (East, North) => (-7, 6, rotation, Mirror::LeftRight),
            (North, East) => (
                1,
                14,
                rotation.then(Rotation::CounterClockwise90),
                Mirror::None,
            ),
            (North, West) => (
                7,
                14,
                rotation.then(Rotation::CounterClockwise90),
                Mirror::LeftRight,
            ),
            (South, West) => (7, -8, rotation.then(Rotation::Clockwise90), Mirror::None),
            (South, East) => (
                1,
                -8,
                rotation.then(Rotation::Clockwise90),
                Mirror::LeftRight,
            ),
            (West, North) => (15, 6, rotation.then(Rotation::Clockwise180), Mirror::None),
            (West, South) => (15, 0, rotation, Mirror::FrontBack),
            _ => (0, 0, rotation, Mirror::None),
        };
        let pos = relative(
            relative(room_pos, rotation.rotate(East), east),
            rotation.rotate(South),
            south,
        );
        let name = floor.room_2x2(self.random);
        self.pieces
            .push(mansion_piece(&name, pos, piece_rotation, mirror));
    }

    fn room_2x2_secret(&mut self, room_pos: [i32; 3], rotation: Rotation, floor: &Floor) {
        let pos = relative(room_pos, rotation.rotate(Direction::East), 1);
        self.pieces.push(mansion_piece(
            &floor.room_2x2_secret,
            pos,
            rotation,
            Mirror::None,
        ));
    }
}
