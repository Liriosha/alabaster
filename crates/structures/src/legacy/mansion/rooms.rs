use calcite_random::RandomSource;

use crate::tuning::{MansionFloor, Numbered, legacy};

pub type Floor = MansionFloor;

pub fn floors() -> &'static [MansionFloor; 3] {
    &legacy().mansion.floors
}

fn numbered(numbered: &Numbered, random: &mut impl RandomSource) -> String {
    format!(
        "{}{}",
        numbered.prefix,
        random.next_int_bounded(numbered.count) + 1
    )
}

fn stairs_or(
    stairs: bool,
    name: &Option<String>,
    room: &Numbered,
    random: &mut impl RandomSource,
) -> String {
    match (stairs, name) {
        (true, Some(name)) => name.clone(),
        _ => numbered(room, random),
    }
}

impl MansionFloor {
    pub fn room_1x1(&self, random: &mut impl RandomSource) -> String {
        numbered(&self.room_1x1, random)
    }

    pub fn room_1x1_secret(&self, random: &mut impl RandomSource) -> String {
        numbered(&self.room_1x1_secret, random)
    }

    pub fn room_1x2_side(&self, random: &mut impl RandomSource, stairs: bool) -> String {
        stairs_or(stairs, &self.stairs_side, &self.room_1x2_side, random)
    }

    pub fn room_1x2_front(&self, random: &mut impl RandomSource, stairs: bool) -> String {
        stairs_or(stairs, &self.stairs_front, &self.room_1x2_front, random)
    }

    pub fn room_1x2_secret(&self, random: &mut impl RandomSource) -> String {
        numbered(&self.room_1x2_secret, random)
    }

    pub fn room_2x2(&self, random: &mut impl RandomSource) -> String {
        numbered(&self.room_2x2, random)
    }
}
