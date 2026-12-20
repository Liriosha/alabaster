use calcite_data::Direction;
use calcite_random::{LegacyRandom, RandomSource};

use crate::geometry::{HORIZONTAL, shuffle};

pub const CLEAR: i32 = 0;
pub const CORRIDOR: i32 = 1;
pub const ROOM: i32 = 2;
pub const START_ROOM: i32 = 3;
const TEST_ROOM: i32 = 4;
pub const BLOCKED: i32 = 5;
pub const ROOM_1X1: i32 = 65536;
pub const ROOM_1X2: i32 = 131_072;
pub const ROOM_2X2: i32 = 262_144;
pub const ROOM_ORIGIN_FLAG: i32 = 1_048_576;
pub const ROOM_DOOR_FLAG: i32 = 2_097_152;
pub const ROOM_STAIRS_FLAG: i32 = 4_194_304;
pub const ROOM_CORRIDOR_FLAG: i32 = 8_388_608;
pub const ROOM_TYPE_MASK: i32 = 983_040;
pub const ROOM_ID_MASK: i32 = 65535;
const SIZE: i32 = 11;
pub const ENTRANCE: [i32; 2] = [7, 4];
const FIRST_ROOM_ID: i32 = 10;

#[derive(Clone)]
pub struct SimpleGrid {
    cells: Vec<i32>,
    pub width: i32,
    pub height: i32,
    outside: i32,
}

impl SimpleGrid {
    fn new(width: i32, height: i32, outside: i32) -> SimpleGrid {
        SimpleGrid {
            cells: vec![0; (width * height) as usize],
            width,
            height,
            outside,
        }
    }

    pub fn set(&mut self, x: i32, y: i32, value: i32) {
        if x >= 0 && x < self.width && y >= 0 && y < self.height {
            self.cells[(x * self.height + y) as usize] = value;
        }
    }

    fn fill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, value: i32) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(x, y, value);
            }
        }
    }

    pub fn get(&self, x: i32, y: i32) -> i32 {
        if x >= 0 && x < self.width && y >= 0 && y < self.height {
            self.cells[(x * self.height + y) as usize]
        } else {
            self.outside
        }
    }

    fn set_if(&mut self, x: i32, y: i32, if_value: i32, value: i32) {
        if self.get(x, y) == if_value {
            self.set(x, y, value);
        }
    }

    fn edges_to(&self, x: i32, y: i32, value: i32) -> bool {
        self.get(x - 1, y) == value
            || self.get(x + 1, y) == value
            || self.get(x, y + 1) == value
            || self.get(x, y - 1) == value
    }
}

pub fn is_house(grid: &SimpleGrid, x: i32, y: i32) -> bool {
    matches!(grid.get(x, y), CORRIDOR | ROOM | START_ROOM | TEST_ROOM)
}

pub fn step(direction: Direction) -> [i32; 2] {
    let [x, _, z] = direction.offset();
    [x, z]
}

fn from_2d(value: i32) -> Direction {
    match value {
        0 => Direction::South,
        1 => Direction::West,
        2 => Direction::North,
        _ => Direction::East,
    }
}

pub struct MansionGrid {
    pub base: SimpleGrid,
    pub third_floor: SimpleGrid,
    pub floor_rooms: [SimpleGrid; 3],
}

impl MansionGrid {
    pub fn is_room_id(&self, x: i32, y: i32, floor: usize, room_id: i32) -> bool {
        self.floor_rooms[floor].get(x, y) & ROOM_ID_MASK == room_id
    }

    pub fn room_direction_1x2(
        &self,
        x: i32,
        y: i32,
        floor: usize,
        room_id: i32,
    ) -> Option<Direction> {
        HORIZONTAL.into_iter().find(|&direction| {
            let [dx, dy] = step(direction);
            self.is_room_id(x + dx, y + dy, floor, room_id)
        })
    }

    pub fn new(random: &mut LegacyRandom) -> MansionGrid {
        let [ex, ey] = ENTRANCE;
        let mut base = SimpleGrid::new(SIZE, SIZE, BLOCKED);
        base.fill(ex, ey, ex + 1, ey + 1, START_ROOM);
        base.fill(ex - 1, ey, ex - 1, ey + 1, ROOM);
        base.fill(ex + 2, ey - 2, ex + 3, ey + 3, BLOCKED);
        base.fill(ex + 1, ey - 2, ex + 1, ey - 1, CORRIDOR);
        base.fill(ex + 1, ey + 2, ex + 1, ey + 3, CORRIDOR);
        base.set(ex - 1, ey - 1, CORRIDOR);
        base.set(ex - 1, ey + 2, CORRIDOR);
        base.fill(0, 0, 11, 1, BLOCKED);
        base.fill(0, 9, 11, 11, BLOCKED);
        recursive_corridor(random, &mut base, ex, ey - 2, Direction::West, 6);
        recursive_corridor(random, &mut base, ex, ey + 3, Direction::West, 6);
        recursive_corridor(random, &mut base, ex - 2, ey - 1, Direction::West, 3);
        recursive_corridor(random, &mut base, ex - 2, ey + 2, Direction::West, 3);
        while clean_edges(&mut base) {}
        let mut floor_rooms = [
            SimpleGrid::new(SIZE, SIZE, BLOCKED),
            SimpleGrid::new(SIZE, SIZE, BLOCKED),
            SimpleGrid::new(SIZE, SIZE, BLOCKED),
        ];
        identify_rooms(random, &base, &mut floor_rooms[0]);
        identify_rooms(random, &base, &mut floor_rooms[1]);
        floor_rooms[0].fill(ex + 1, ey, ex + 1, ey + 1, ROOM_CORRIDOR_FLAG);
        floor_rooms[1].fill(ex + 1, ey, ex + 1, ey + 1, ROOM_CORRIDOR_FLAG);
        let mut grid = MansionGrid {
            third_floor: SimpleGrid::new(base.width, base.height, BLOCKED),
            base,
            floor_rooms,
        };
        grid.setup_third_floor(random);
        let mut third_rooms =
            std::mem::replace(&mut grid.floor_rooms[2], SimpleGrid::new(0, 0, BLOCKED));
        identify_rooms(random, &grid.third_floor, &mut third_rooms);
        grid.floor_rooms[2] = third_rooms;
        grid
    }

    fn setup_third_floor(&mut self, random: &mut LegacyRandom) {
        let (width, height) = (self.third_floor.width, self.third_floor.height);
        let mut potential = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let data = self.floor_rooms[1].get(x, y);
                if data & ROOM_TYPE_MASK == ROOM_1X2 && data & ROOM_DOOR_FLAG == ROOM_DOOR_FLAG {
                    potential.push([x, y]);
                }
            }
        }
        if potential.is_empty() {
            self.third_floor.fill(0, 0, width, height, BLOCKED);
            return;
        }
        let [rx, ry] = potential[random.next_int_bounded(potential.len() as i32) as usize];
        let data = self.floor_rooms[1].get(rx, ry);
        self.floor_rooms[1].set(rx, ry, data | ROOM_STAIRS_FLAG);
        let direction = self
            .room_direction_1x2(rx, ry, 1, data & ROOM_ID_MASK)
            .expect("a 1x2 room has a second cell");
        let [dx, dy] = step(direction);
        let [end_x, end_y] = [rx + dx, ry + dy];
        for y in 0..height {
            for x in 0..width {
                if !is_house(&self.base, x, y) {
                    self.third_floor.set(x, y, BLOCKED);
                } else if x == rx && y == ry {
                    self.third_floor.set(x, y, START_ROOM);
                } else if x == end_x && y == end_y {
                    self.third_floor.set(x, y, START_ROOM);
                    self.floor_rooms[2].set(x, y, ROOM_CORRIDOR_FLAG);
                }
            }
        }
        let corridors: Vec<Direction> = HORIZONTAL
            .into_iter()
            .filter(|&direction| {
                let [dx, dy] = step(direction);
                self.third_floor.get(end_x + dx, end_y + dy) == CLEAR
            })
            .collect();
        if corridors.is_empty() {
            self.third_floor.fill(0, 0, width, height, BLOCKED);
            self.floor_rooms[1].set(rx, ry, data);
        } else {
            let direction = corridors[random.next_int_bounded(corridors.len() as i32) as usize];
            let [dx, dy] = step(direction);
            recursive_corridor(
                random,
                &mut self.third_floor,
                end_x + dx,
                end_y + dy,
                direction,
                4,
            );
            while clean_edges(&mut self.third_floor) {}
        }
    }
}

fn recursive_corridor(
    random: &mut LegacyRandom,
    grid: &mut SimpleGrid,
    x: i32,
    y: i32,
    heading: Direction,
    depth: i32,
) {
    if depth <= 0 {
        return;
    }
    let [hx, hy] = step(heading);
    grid.set(x, y, CORRIDOR);
    grid.set_if(x + hx, y + hy, CLEAR, CORRIDOR);
    for _ in 0..8 {
        let next = from_2d(random.next_int_bounded(4));
        if next != heading.opposite() && (next != Direction::East || !random.next_boolean()) {
            let [nx, ny] = [x + hx, y + hy];
            let [sx, sy] = step(next);
            if grid.get(nx + sx, ny + sy) == CLEAR && grid.get(nx + sx * 2, ny + sy * 2) == CLEAR {
                recursive_corridor(random, grid, x + hx + sx, y + hy + sy, next, depth - 1);
                break;
            }
        }
    }
    let [cx, cy] = step(heading.clockwise());
    let [ccx, ccy] = step(heading.counter_clockwise());
    grid.set_if(x + cx, y + cy, CLEAR, ROOM);
    grid.set_if(x + ccx, y + ccy, CLEAR, ROOM);
    grid.set_if(x + hx + cx, y + hy + cy, CLEAR, ROOM);
    grid.set_if(x + hx + ccx, y + hy + ccy, CLEAR, ROOM);
    grid.set_if(x + hx * 2, y + hy * 2, CLEAR, ROOM);
    grid.set_if(x + cx * 2, y + cy * 2, CLEAR, ROOM);
    grid.set_if(x + ccx * 2, y + ccy * 2, CLEAR, ROOM);
}

fn clean_edges(grid: &mut SimpleGrid) -> bool {
    let mut touched = false;
    for y in 0..grid.height {
        for x in 0..grid.width {
            if grid.get(x, y) != CLEAR {
                continue;
            }
            let house = |dx: i32, dy: i32| i32::from(is_house(grid, x + dx, y + dy));
            let direct = house(1, 0) + house(-1, 0) + house(0, 1) + house(0, -1);
            let fill = if direct >= 3 {
                true
            } else if direct == 2 {
                house(1, 1) + house(-1, 1) + house(1, -1) + house(-1, -1) <= 1
            } else {
                false
            };
            if fill {
                grid.set(x, y, ROOM);
                touched = true;
            }
        }
    }
    touched
}

fn identify_rooms(random: &mut LegacyRandom, from: &SimpleGrid, rooms: &mut SimpleGrid) {
    let mut positions = Vec::new();
    for y in 0..from.height {
        for x in 0..from.width {
            if from.get(x, y) == ROOM {
                positions.push([x, y]);
            }
        }
    }
    shuffle(&mut positions, random);
    let mut room_id = FIRST_ROOM_ID;
    for [x, y] in positions {
        if rooms.get(x, y) != CLEAR {
            continue;
        }
        let (mut x0, mut x1, mut y0, mut y1) = (x, x, y, y);
        let free = |dx: i32, dy: i32| {
            rooms.get(x + dx, y + dy) == CLEAR && from.get(x + dx, y + dy) == ROOM
        };
        let room_type = if free(1, 0) && free(0, 1) && free(1, 1) {
            x1 += 1;
            y1 += 1;
            ROOM_2X2
        } else if free(-1, 0) && free(0, 1) && free(-1, 1) {
            x0 -= 1;
            y1 += 1;
            ROOM_2X2
        } else if free(-1, 0) && free(0, -1) && free(-1, -1) {
            x0 -= 1;
            y0 -= 1;
            ROOM_2X2
        } else if free(1, 0) {
            x1 += 1;
            ROOM_1X2
        } else if free(0, 1) {
            y1 += 1;
            ROOM_1X2
        } else if free(-1, 0) {
            x0 -= 1;
            ROOM_1X2
        } else if free(0, -1) {
            y0 -= 1;
            ROOM_1X2
        } else {
            ROOM_1X1
        };
        let mut door_x = if random.next_boolean() { x0 } else { x1 };
        let mut door_y = if random.next_boolean() { y0 } else { y1 };
        let mut door_flag = ROOM_DOOR_FLAG;
        if !from.edges_to(door_x, door_y, CORRIDOR) {
            door_x = if door_x == x0 { x1 } else { x0 };
            door_y = if door_y == y0 { y1 } else { y0 };
            if !from.edges_to(door_x, door_y, CORRIDOR) {
                door_y = if door_y == y0 { y1 } else { y0 };
                if !from.edges_to(door_x, door_y, CORRIDOR) {
                    door_x = if door_x == x0 { x1 } else { x0 };
                    door_y = if door_y == y0 { y1 } else { y0 };
                    if !from.edges_to(door_x, door_y, CORRIDOR) {
                        door_flag = 0;
                        door_x = x0;
                        door_y = y0;
                    }
                }
            }
        }
        for ry in y0..=y1 {
            for rx in x0..=x1 {
                let value = if rx == door_x && ry == door_y {
                    ROOM_ORIGIN_FLAG | door_flag | room_type | room_id
                } else {
                    room_type | room_id
                };
                rooms.set(rx, ry, value);
            }
        }
        room_id += 1;
    }
}
