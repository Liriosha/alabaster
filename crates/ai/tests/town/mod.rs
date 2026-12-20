#![allow(dead_code)]

pub mod farm;
pub mod rest;
pub mod social;

use std::collections::HashMap;

use calcite_ai::brain::mobs::villager::{PoiKinds, VillagerFacts, VillagerView};
use calcite_ai::brain::{
    BrainBody, BrainView, GlobalPos, Living, MemoryKind, MemoryValue, Mind, PackedMemory, Seer,
};
use calcite_random::{LegacyRandom, RandomSource};

pub const OVERWORLD: &str = "minecraft:overworld";
pub const NETHER: &str = "minecraft:the_nether";
pub const NONE: u32 = 0;
pub const FARMER: u32 = 1;
pub const NITWIT: u32 = 2;
pub const ARMORER: u32 = 3;
pub const PROFESSIONS: i32 = 4;
pub const HOME: u16 = 0;
pub const MEETING: u16 = 1;
pub const COMPOSTER: u16 = 3;
pub const BLAST_FURNACE: u16 = 4;
const HALF_WIDTH: f32 = 0.6 / 2.0;
const HEIGHT: f32 = 1.95;

pub struct Townie {
    pub id: i32,
    pub position: [f64; 3],
    pub baby: bool,
    pub sleeping: bool,
    pub alive: bool,
    pub profession: u32,
    pub xp: i32,
    pub tier: i32,
    pub food_level: i32,
    pub stacks: [(u32, i32); 8],
    pub mind: Mind,
    pub log: Vec<String>,
    pub path_script: LegacyRandom,
}

impl Townie {
    pub fn new(id: i32, seed: i64, memories: &[MemoryKind]) -> Townie {
        let mut mind = Mind::default();
        for &kind in memories {
            mind.memories.register(kind);
        }
        Townie {
            id,
            position: [0.5, 0.0, 0.5],
            baby: false,
            sleeping: false,
            alive: true,
            profession: NONE,
            xp: 0,
            tier: 1,
            food_level: 0,
            stacks: [(0, 0); 8],
            mind,
            log: Vec::new(),
            path_script: LegacyRandom::new(seed + 1),
        }
    }

    pub fn block(&self) -> [i32; 3] {
        self.position.map(|axis| axis.floor() as i32)
    }

    fn facts(&self) -> VillagerFacts {
        VillagerFacts {
            profession: self.profession,
            xp: self.xp,
            level: self.tier,
        }
    }

    fn touches_block(&self, pos: [i32; 3]) -> bool {
        let half = f64::from(HALF_WIDTH);
        let low = [
            self.position[0] - half,
            self.position[1],
            self.position[2] - half,
        ];
        let high = [
            self.position[0] + half,
            self.position[1] + f64::from(HEIGHT),
            self.position[2] + half,
        ];
        (0..3).all(|axis| low[axis] < f64::from(pos[axis] + 1) && high[axis] > f64::from(pos[axis]))
    }
}

pub struct Poi {
    pub pos: [i32; 3],
    pub kind: u16,
    pub free: i32,
}

#[derive(Clone, Copy)]
pub struct KindFacts {
    pub hash: i32,
    pub max_tickets: i32,
    pub valid_range: i32,
}

pub struct Town {
    pub body: Townie,
    pub neighbours: Vec<Townie>,
    pub pois: Vec<Poi>,
    pub beds: HashMap<[i32; 3], bool>,
    pub kinds: HashMap<u16, KindFacts>,
    pub level_random: LegacyRandom,
    pub time: i64,
    pub farm: farm::Farm,
    pub rest: rest::Rest,
    pub social: social::Social,
}

impl Town {
    pub fn read_kinds(vanilla: &[String]) -> HashMap<u16, KindFacts> {
        let mut kinds = HashMap::new();
        for line in vanilla.iter().filter(|line| line.starts_with("kind ")) {
            let fields: Vec<i64> = line
                .split(' ')
                .skip(1)
                .map(|field| field.parse().expect("kind lines hold numbers"))
                .collect();
            let facts = KindFacts {
                hash: fields[1] as i32,
                max_tickets: fields[2] as i32,
                valid_range: fields[3] as i32,
            };
            kinds.insert(fields[0] as u16, facts);
        }
        kinds
    }

    pub fn add_poi(&mut self, pos: [i32; 3], kind: u16, occupied: bool) {
        let free = if occupied {
            0
        } else {
            self.kinds[&kind].max_tickets
        };
        self.pois.push(Poi { pos, kind, free });
    }

    fn neighbour(&self, id: i32) -> Option<&Townie> {
        self.neighbours.iter().find(|neighbour| neighbour.id == id)
    }

    fn townie(&self, id: i32) -> Option<&Townie> {
        if id == self.body.id {
            Some(&self.body)
        } else {
            self.neighbour(id)
        }
    }

    fn here(&self, at: &GlobalPos) -> bool {
        at.dimension == OVERWORLD
    }

    fn in_range(&self, center: [i32; 3], radius: i32, test: impl Fn(&Poi) -> bool) -> Vec<&Poi> {
        let reach = radius.div_euclid(16) + 1;
        let mut found = Vec::new();
        for z in chunk(center[2]) - reach..=chunk(center[2]) + reach {
            for x in chunk(center[0]) - reach..=chunk(center[0]) + reach {
                let mut in_chunk: Vec<&Poi> = self
                    .pois
                    .iter()
                    .filter(|poi| chunk(poi.pos[0]) == x && chunk(poi.pos[2]) == z)
                    .collect();
                in_chunk.sort_by_key(|poi| chunk(poi.pos[1]));
                found.extend(in_chunk.into_iter().filter(|poi| test(poi)));
            }
        }
        found
            .into_iter()
            .filter(|poi| {
                (poi.pos[0] - center[0]).abs() <= radius && (poi.pos[2] - center[2]).abs() <= radius
            })
            .filter(|poi| {
                (0..3)
                    .map(|axis| (poi.pos[axis] - center[axis]).pow(2))
                    .sum::<i32>()
                    <= radius * radius
            })
            .collect()
    }
}

fn chunk(axis: i32) -> i32 {
    axis >> 4
}

impl BrainView for Town {
    fn mind(&self) -> &Mind {
        &self.body.mind
    }

    fn mind_mut(&mut self) -> &mut Mind {
        &mut self.body.mind
    }

    fn level_random(&mut self) -> &mut LegacyRandom {
        &mut self.level_random
    }

    fn game_time(&self) -> i64 {
        self.time
    }
}

impl BrainBody for Town {
    fn position(&self) -> [f64; 3] {
        self.body.position
    }

    fn baby(&self) -> bool {
        self.body.baby
    }

    fn dimension(&self) -> String {
        OVERWORLD.to_owned()
    }
}

impl Seer for Town {
    fn me(&self) -> i32 {
        self.body.id
    }

    fn remember_for(&mut self, other: i32, kind: MemoryKind, value: Option<MemoryValue>) {
        let Some(townie) = self
            .neighbours
            .iter_mut()
            .find(|neighbour| neighbour.id == other)
        else {
            return;
        };
        match value {
            Some(value) => townie.mind.memories.restore(PackedMemory {
                kind,
                value,
                time_to_live: None,
            }),
            None => townie.mind.memories.erase(kind),
        }
    }

    fn living(&self, id: i32) -> Option<Living> {
        self.seen(id)
    }

    fn has_passenger(&self, _id: i32) -> bool {
        false
    }

    fn sees(&mut self, target: &Living) -> bool {
        self.social.sight.contains(&target.id())
    }
}

impl VillagerView for Town {
    fn sleeping(&self) -> bool {
        self.body.sleeping
    }

    fn facts(&self) -> VillagerFacts {
        self.body.facts()
    }

    fn villager(&self, id: i32) -> Option<(VillagerFacts, bool)> {
        self.townie(id).map(|townie| (townie.facts(), townie.alive))
    }

    fn memory_of(&self, other: i32, kind: MemoryKind) -> Option<MemoryValue> {
        let townie = self.townie(other)?;
        townie
            .mind
            .memories
            .values()
            .find(|(held, _, _)| *held == kind)
            .map(|(_, value, _)| value.clone())
    }

    fn unemployed(&self, profession: u32) -> bool {
        profession == NONE
    }

    fn nitwit(&self, profession: u32) -> bool {
        profession == NITWIT
    }

    fn farmer(&self, profession: u32) -> bool {
        profession == FARMER
    }

    fn unemployed_profession(&self) -> u32 {
        NONE
    }

    fn holds_job_site(&self, profession: u32, kind: u16) -> bool {
        (profession == FARMER && kind == COMPOSTER)
            || (profession == ARMORER && kind == BLAST_FURNACE)
    }

    fn profession_holding(&self, kind: u16) -> Option<u32> {
        (0..PROFESSIONS as u32).find(|&profession| self.holds_job_site(profession, kind))
    }

    fn set_profession(&mut self, profession: u32) {
        self.body.profession = profession;
        self.body.log.push(format!("profession {profession}"));
    }

    fn refresh_brain(&mut self) {
        self.body.log.push("refresh".to_owned());
    }

    fn pois_with_space(
        &mut self,
        kinds: &PoiKinds,
        center: [i32; 3],
        radius: i32,
    ) -> Vec<([i32; 3], u16)> {
        self.in_range(center, radius, |poi| kinds.test(poi.kind) && poi.free > 0)
            .into_iter()
            .map(|poi| (poi.pos, poi.kind))
            .collect()
    }

    fn poi_type(&mut self, at: &GlobalPos) -> Option<u16> {
        if !self.here(at) {
            return None;
        }
        self.pois
            .iter()
            .find(|poi| poi.pos == at.pos)
            .map(|poi| poi.kind)
    }

    fn take_poi(&mut self, kinds: &PoiKinds, pos: [i32; 3]) {
        let taken = self
            .pois_with_space(kinds, pos, 1)
            .into_iter()
            .find(|(found, _)| *found == pos);
        if taken.is_some() {
            let poi = self
                .pois
                .iter_mut()
                .find(|poi| poi.pos == pos && kinds.test(poi.kind) && poi.free > 0)
                .expect("a poi with space was found");
            poi.free -= 1;
        }
    }

    fn note_poi_update(&mut self, _pos: [i32; 3]) {}

    fn release_poi(&mut self, at: &GlobalPos) {
        let kinds = self.kinds.clone();
        let Some(poi) = self.pois.iter_mut().find(|poi| poi.pos == at.pos) else {
            return;
        };
        if poi.free < kinds[&poi.kind].max_tickets {
            poi.free += 1;
        }
    }

    fn poi_type_hash(&self, kind: u16) -> i32 {
        self.kinds[&kind].hash
    }

    fn poi_valid_range(&self, kind: u16) -> i32 {
        self.kinds[&kind].valid_range
    }

    fn path_to_any(&mut self, targets: &[[i32; 3]], reach: i32) -> Option<([i32; 3], bool)> {
        let mut line = format!("paths {reach}");
        for [x, y, z] in targets {
            line.push_str(&format!(" {x},{y},{z}"));
        }
        let mut sorted = targets.to_vec();
        sorted.sort();
        let outcome = self.body.path_script.next_int_bounded(4);
        self.body.log.push(format!("{line} -> {outcome}"));
        if outcome == 0 {
            return None;
        }
        let target = sorted[self.body.path_script.next_int_bounded(sorted.len() as i32) as usize];
        Some((target, outcome != 1))
    }

    fn path_reaches_for(&mut self, other: i32, [x, y, z]: [i32; 3], accuracy: i32) -> bool {
        let Some(townie) = self
            .neighbours
            .iter_mut()
            .find(|neighbour| neighbour.id == other)
        else {
            return false;
        };
        let outcome = townie.path_script.next_int_bounded(3);
        townie
            .log
            .push(format!("path {x},{y},{z} {accuracy} -> {outcome}"));
        outcome == 2
    }

    fn bed_occupied(&self, pos: [i32; 3]) -> Option<bool> {
        self.beds.get(&pos).copied()
    }

    fn villager_sleeping_in(&self, pos: [i32; 3]) -> bool {
        std::iter::once(&self.body)
            .chain(&self.neighbours)
            .any(|townie| townie.sleeping && townie.touches_block(pos))
    }

    fn entity_event(&mut self, entity: i32, event: u8) {
        if let Some(townie) = std::iter::once(&mut self.body)
            .chain(self.neighbours.iter_mut())
            .find(|townie| townie.id == entity)
        {
            townie.log.push(format!("event {event}"));
        }
    }
}

pub fn around(script: &mut LegacyRandom, spread: i32) -> i32 {
    script.next_int_bounded(spread * 2 + 1) - spread
}
