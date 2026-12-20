use calcite_ai::{
    Followee, FollowerView, Glimpse, Seat, ShoulderRiderView, TamableView, body_box,
    boxes_intersect,
};

use super::pack::OWNER;
use super::world::World;

const PIG_SIZE: [f32; 2] = [0.9, 0.9];
const PIG_EYE: f64 = 0.765f32 as f64;

pub struct Flier {
    pub id: i32,
    pub position: [f64; 3],
    pub invisible: bool,
    pub look_wanted: [f64; 3],
}

impl Flier {
    fn followee(&self) -> Followee {
        let glimpse = Glimpse {
            id: self.id,
            position: self.position,
            eye_y: self.position[1] + PIG_EYE,
            rotation: [0.0; 2],
            alive: true,
            size: PIG_SIZE,
        };
        Followee {
            glimpse,
            invisible: self.invisible,
            look_wanted: self.look_wanted,
        }
    }
}

#[derive(Default)]
pub struct Flock {
    pub flying: bool,
    pub pigs: Vec<Flier>,
    pub owner_flying: bool,
    pub owner_wet: bool,
    pub owner_in_powder_snow: bool,
    pub shoulder_ready: bool,
    pub shoulder_accepts: bool,
}

impl FollowerView for World {
    fn followable_mobs(&self, inflate: f64) -> Vec<Followee> {
        let [low, high] = body_box(self.body.position, [self.body.width, self.body.height]);
        let area = [
            low.map(|axis| axis - inflate),
            high.map(|axis| axis + inflate),
        ];
        self.hunt
            .flock
            .pigs
            .iter()
            .filter(|pig| boxes_intersect(area, body_box(pig.position, PIG_SIZE)))
            .map(Flier::followee)
            .collect()
    }

    fn followee(&self, id: i32) -> Option<Followee> {
        self.hunt
            .flock
            .pigs
            .iter()
            .find(|pig| pig.id == id)
            .map(Flier::followee)
    }
}

impl ShoulderRiderView for World {
    fn owner_seat(&self) -> Option<Seat> {
        let owner = self.owner()?;
        let flock = &self.hunt.flock;
        Some(Seat {
            glimpse: owner.glimpse,
            spectator: owner.spectator,
            flying: flock.owner_flying,
            in_water: flock.owner_wet,
            in_powder_snow: flock.owner_in_powder_snow,
        })
    }

    fn can_sit_on_shoulder(&self) -> bool {
        self.hunt.flock.shoulder_ready
    }

    fn in_sitting_pose(&self) -> bool {
        self.hunt.den.sitting
    }

    fn sit_on_shoulder(&mut self, owner: i32) -> bool {
        let accepts = self.hunt.flock.shoulder_accepts;
        debug_assert_eq!(owner, OWNER);
        self.events.push(format!("shoulder {owner} {accepts}"));
        accepts
    }
}
