use calcite_data::Direction;

use crate::geometry::Rotation;
use crate::legacy::mansion::grid::{SimpleGrid, is_house};
use crate::legacy::mansion::placer::{Placer, relative};

impl Placer<'_> {
    pub(super) fn roof(
        &mut self,
        origin: [i32; 3],
        rotation: Rotation,
        grid: &SimpleGrid,
        above_grid: Option<&SimpleGrid>,
    ) {
        let east = |pos, distance| relative(pos, rotation.rotate(Direction::East), distance);
        let south = |pos, distance| relative(pos, rotation.rotate(Direction::South), distance);
        let west = |pos, distance| relative(pos, rotation.rotate(Direction::West), distance);
        let north = |pos, distance| relative(pos, rotation.rotate(Direction::North), distance);
        let turned = |turn| rotation.then(turn);
        let house = |x: i32, y: i32| is_house(grid, x, y);
        let covered = |x: i32, y: i32| above_grid.is_some_and(|above| is_house(above, x, y));
        for y in 0..grid.height {
            for x in 0..grid.width {
                if !house(x, y) || covered(x, y) {
                    continue;
                }
                let position = self.cell(origin, rotation, x, y, 0);
                let [px, py, pz] = position;
                self.add("roof", [px, py + 3, pz], rotation);
                if !house(x + 1, y) {
                    self.add("roof_front", east(position, 6), rotation);
                }
                if !house(x - 1, y) {
                    self.add(
                        "roof_front",
                        south(east(position, 0), 7),
                        turned(Rotation::Clockwise180),
                    );
                }
                if !house(x, y - 1) {
                    self.add(
                        "roof_front",
                        west(position, 1),
                        turned(Rotation::CounterClockwise90),
                    );
                }
                if !house(x, y + 1) {
                    self.add(
                        "roof_front",
                        south(east(position, 6), 6),
                        turned(Rotation::Clockwise90),
                    );
                }
            }
        }
        if above_grid.is_some() {
            for y in 0..grid.height {
                for x in 0..grid.width {
                    if !house(x, y) || !covered(x, y) {
                        continue;
                    }
                    let position = self.cell(origin, rotation, x, y, 0);
                    if !house(x + 1, y) {
                        self.add("small_wall", east(position, 7), rotation);
                    }
                    if !house(x - 1, y) {
                        self.add(
                            "small_wall",
                            south(west(position, 1), 6),
                            turned(Rotation::Clockwise180),
                        );
                    }
                    if !house(x, y - 1) {
                        self.add(
                            "small_wall",
                            north(west(position, 0), 1),
                            turned(Rotation::CounterClockwise90),
                        );
                    }
                    if !house(x, y + 1) {
                        self.add(
                            "small_wall",
                            south(east(position, 6), 7),
                            turned(Rotation::Clockwise90),
                        );
                    }
                    if !house(x + 1, y) {
                        if !house(x, y - 1) {
                            self.add("small_wall_corner", north(east(position, 7), 2), rotation);
                        }
                        if !house(x, y + 1) {
                            self.add(
                                "small_wall_corner",
                                south(east(position, 8), 7),
                                turned(Rotation::Clockwise90),
                            );
                        }
                    }
                    if !house(x - 1, y) {
                        if !house(x, y - 1) {
                            self.add(
                                "small_wall_corner",
                                north(west(position, 2), 1),
                                turned(Rotation::CounterClockwise90),
                            );
                        }
                        if !house(x, y + 1) {
                            self.add(
                                "small_wall_corner",
                                south(west(position, 1), 8),
                                turned(Rotation::Clockwise180),
                            );
                        }
                    }
                }
            }
        }
        for y in 0..grid.height {
            for x in 0..grid.width {
                if !house(x, y) || covered(x, y) {
                    continue;
                }
                let position = self.cell(origin, rotation, x, y, 0);
                if !house(x + 1, y) {
                    let edge = east(position, 6);
                    if !house(x, y + 1) {
                        self.add("roof_corner", south(edge, 6), rotation);
                    } else if house(x + 1, y + 1) {
                        self.add("roof_inner_corner", south(edge, 5), rotation);
                    }
                    if !house(x, y - 1) {
                        self.add("roof_corner", edge, turned(Rotation::CounterClockwise90));
                    } else if house(x + 1, y - 1) {
                        self.add(
                            "roof_inner_corner",
                            north(east(position, 9), 2),
                            turned(Rotation::Clockwise90),
                        );
                    }
                }
                if !house(x - 1, y) {
                    let edge = south(east(position, 0), 0);
                    if !house(x, y + 1) {
                        self.add("roof_corner", south(edge, 6), turned(Rotation::Clockwise90));
                    } else if house(x - 1, y + 1) {
                        self.add(
                            "roof_inner_corner",
                            west(south(edge, 8), 3),
                            turned(Rotation::CounterClockwise90),
                        );
                    }
                    if !house(x, y - 1) {
                        self.add("roof_corner", edge, turned(Rotation::Clockwise180));
                    } else if house(x - 1, y - 1) {
                        self.add(
                            "roof_inner_corner",
                            south(edge, 1),
                            turned(Rotation::Clockwise180),
                        );
                    }
                }
            }
        }
    }
}
