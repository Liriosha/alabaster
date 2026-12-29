use std::collections::HashMap;

use calcite_ai::{
    Combatant, Controlled, DoorOpenerView, Glimpse, GolemView, VillageView, VillageWalkerView,
    boxes_intersect,
};
use calcite_random::{LegacyRandom, RandomSource};

use super::bits;
use super::world::{World, bits64};

const NOT_VILLAGE: i32 = 6;
const VILLAGE_KINDS: i32 = 2;
const VILLAGER_SIZE: [f32; 2] = [0.6, 1.95];
const VILLAGER_EYE: f32 = 1.62;
const PATH_ODDS: i32 = 5;
const DOOR_FLAGS: i32 = 10;

pub struct Villager {
    pub id: i32,
    pub position: [f64; 3],
    pub alive: bool,
    pub wants_golem: bool,
    pub reputation: HashMap<i32, i32>,
}

impl Villager {
    pub fn glimpse(&self) -> Glimpse {
        Glimpse {
            id: self.id,
            position: self.position,
            eye_y: self.position[1] + f64::from(VILLAGER_EYE),
            rotation: [0.0; 2],
            alive: self.alive,
            size: VILLAGER_SIZE,
        }
    }

    fn combatant(&self) -> Combatant {
        Combatant {
            glimpse: self.glimpse(),
            seen_by_anyone: self.alive,
            seen_as_enemy: self.alive,
            visibility: 1.0,
            player: false,
            creative_or_spectator: false,
            baby: false,
            in_water: false,
            tame: false,
        }
    }

    fn within(&self, area: [[f64; 3]; 2]) -> bool {
        boxes_intersect(area, calcite_ai::body_box(self.position, VILLAGER_SIZE))
    }
}

pub struct Poi {
    pub pos: [i32; 3],
    pub kind: i32,
    pub occupied: bool,
}

#[derive(Default)]
pub struct Town {
    pub villagers: Vec<Villager>,
    pub pois: Vec<Poi>,
    pub centers: Vec<[i32; 3]>,
    pub level_random: Option<LegacyRandom>,
    pub doors: bool,
    pub target_block: Option<[i32; 3]>,
    pub route: Option<Vec<[i32; 3]>>,
    pub created: Option<(Vec<[i32; 3]>, [i32; 3])>,
}

impl Town {
    pub fn villager(&self, id: i32) -> Option<&Villager> {
        self.villagers.iter().find(|villager| villager.id == id)
    }

    fn pois_in(&self, center: [i32; 3], radius: i32, village_only: bool) -> Vec<[i32; 3]> {
        let reach = radius.div_euclid(16) + 1;
        let (cx, cz) = (center[0] >> 4, center[2] >> 4);
        let mut found = Vec::new();
        for z in cz - reach..=cz + reach {
            for x in cx - reach..=cx + reach {
                let mut chunk: Vec<&Poi> = self
                    .pois
                    .iter()
                    .filter(|poi| poi.pos[0] >> 4 == x && poi.pos[2] >> 4 == z)
                    .collect();
                chunk.sort_by_key(|poi| poi.pos[1] >> 4);
                found.extend(
                    chunk
                        .into_iter()
                        .filter(|poi| (!village_only || poi.kind < VILLAGE_KINDS) && poi.occupied)
                        .map(|poi| poi.pos),
                );
            }
        }
        let radius_sqr = f64::from(radius * radius);
        found
            .into_iter()
            .filter(|pos| {
                (pos[0] - center[0]).abs() <= radius && (pos[2] - center[2]).abs() <= radius
            })
            .filter(|pos| {
                (0..3)
                    .map(|axis| f64::from(pos[axis] - center[axis]).powi(2))
                    .sum::<f64>()
                    <= radius_sqr
            })
            .collect()
    }
}

impl World {
    fn golem_area(&self, inflate: f64) -> [[f64; 3]; 2] {
        let [low, high] =
            calcite_ai::body_box(self.body.position, [self.body.width, self.body.height]);
        [
            low.map(|axis| axis - inflate),
            high.map(|axis| axis + inflate),
        ]
    }
}

impl VillageView for World {
    fn sections_to_village(&mut self, [x, y, z]: [i32; 3]) -> i32 {
        let distances = self.hunt.town.centers.iter().map(|center| {
            (center[0] - x)
                .abs()
                .max((center[1] - y).abs())
                .max((center[2] - z).abs())
        });
        distances.fold(NOT_VILLAGE, i32::min)
    }

    fn level_random(&mut self) -> &mut LegacyRandom {
        self.hunt
            .town
            .level_random
            .as_mut()
            .expect("the village test sets a level random")
    }

    fn occupied_pois(&mut self, center: [i32; 3], radius: i32) -> Vec<[i32; 3]> {
        self.hunt.town.pois_in(center, radius, false)
    }

    fn village_pois(&mut self, center: [i32; 3], radius: i32) -> Vec<[i32; 3]> {
        self.hunt.town.pois_in(center, radius, true)
    }

    fn surface(&self, x: i32, z: i32) -> i32 {
        i32::from(self.stone([x, 0, z]))
    }

    fn villagers_wanting_golem(&self, inflate: f64) -> Vec<[f64; 3]> {
        let area = self.golem_area(inflate);
        self.hunt
            .town
            .villagers
            .iter()
            .filter(|villager| villager.wants_golem && villager.within(area))
            .map(|villager| villager.position)
            .collect()
    }

    fn set_can_open_doors(&mut self, open: bool) {
        self.events.push(format!("doors {open}"));
    }

    fn create_path_to_block(&mut self, block: [i32; 3], accuracy: i32) -> Option<Vec<[i32; 3]>> {
        let found = self.script.next_int_bounded(PATH_ODDS) != 0;
        let [x, y, z] = block;
        self.events
            .push(format!("createPath {x} {y} {z} {accuracy} {found}"));
        if !found {
            return None;
        }
        let from = self.body.block_position();
        let middle = [(from[0] + x) >> 1, y, (from[2] + z) >> 1];
        let nodes = vec![from, middle, block];
        self.hunt.town.target_block = Some(block);
        self.hunt.town.created = Some((nodes.clone(), block));
        Some(nodes)
    }

    fn follow_block_path(&mut self, speed: f64) {
        self.events.push(format!("follow true {}", bits64(speed)));
        let (nodes, [x, y, z]) = self.hunt.town.created.clone().expect("a path was created");
        self.hunt.town.route = Some(nodes);
        self.navigating = true;
        self.target = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
        self.speed = speed;
    }

    fn navigation_target(&self) -> Option<[i32; 3]> {
        self.hunt.town.target_block
    }

    fn width(&self) -> f32 {
        self.body.width
    }

    fn is_wooden_door_at(&self, block: [i32; 3]) -> bool {
        self.hunt.door == Some(block)
    }
}

impl VillageWalkerView for World {
    fn can_deal_with_doors(&self) -> bool {
        self.hunt.town.doors
    }
}

impl DoorOpenerView for World {
    fn set_door_open(&mut self, [x, y, z]: [i32; 3], open: bool) {
        if self.hunt.door != Some([x, y, z]) || self.hunt.door_open == open {
            return;
        }
        self.hunt.door_open = open;
        self.events
            .push(format!("setBlock {x} {y} {z} {DOOR_FLAGS}"));
        let pitch = self.level_random().next_float() * 0.1 + 0.9;
        self.events.push(format!("sound {}", bits(pitch)));
    }
}

impl GolemView for World {
    fn gift_candidates(&self, area: [[f64; 3]; 2]) -> Vec<Combatant> {
        self.villagers_in(area)
    }

    fn offer_flower(&mut self, offer: bool) {
        self.events
            .push(format!("event {}", if offer { 11 } else { 34 }));
    }

    fn accepts_gift(&self, _id: i32) -> bool {
        false
    }

    fn give_flower(&mut self, id: i32) {
        self.events.push(format!("gift {id}"));
    }

    fn villagers_in(&self, area: [[f64; 3]; 2]) -> Vec<Combatant> {
        self.hunt
            .town
            .villagers
            .iter()
            .filter(|villager| villager.within(area))
            .map(Villager::combatant)
            .collect()
    }

    fn reputation(&self, villager: i32, player: i32) -> i32 {
        self.hunt
            .town
            .villager(villager)
            .and_then(|villager| villager.reputation.get(&player).copied())
            .unwrap_or(0)
    }
}

impl calcite_ai::brain::mobs::villager::PoiReleaser for World {
    fn release_poi_memory(&mut self, memory: calcite_ai::brain::MemoryKind) {
        let name = match memory {
            calcite_ai::brain::MemoryKind::MeetingPoint => "meeting_point",
            calcite_ai::brain::MemoryKind::Home => "home",
            calcite_ai::brain::MemoryKind::JobSite => "job_site",
            _ => "potential_job_site",
        };
        self.events.push(format!("release {name}"));
    }
}
