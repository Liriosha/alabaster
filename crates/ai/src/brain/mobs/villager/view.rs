use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{GlobalPos, MemoryValue};
use crate::brain::view::Seer;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PoiKinds(pub Vec<u16>);

impl PoiKinds {
    pub fn test(&self, kind: u16) -> bool {
        self.0.contains(&kind)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VillagerFacts {
    pub profession: u32,
    pub xp: i32,
    pub level: i32,
}

pub trait VillagerView: Seer {
    fn sleeping(&self) -> bool;

    fn facts(&self) -> VillagerFacts;

    fn villager(&self, id: i32) -> Option<(VillagerFacts, bool)>;

    fn memory_of(&self, other: i32, kind: MemoryKind) -> Option<MemoryValue>;

    fn unemployed(&self, profession: u32) -> bool;

    fn nitwit(&self, profession: u32) -> bool;

    fn farmer(&self, profession: u32) -> bool;

    fn unemployed_profession(&self) -> u32;

    fn holds_job_site(&self, profession: u32, kind: u16) -> bool;

    fn profession_holding(&self, kind: u16) -> Option<u32>;

    fn set_profession(&mut self, profession: u32);

    fn refresh_brain(&mut self);

    fn pois_with_space(
        &mut self,
        kinds: &PoiKinds,
        center: [i32; 3],
        radius: i32,
    ) -> Vec<([i32; 3], u16)>;

    fn poi_type(&mut self, at: &GlobalPos) -> Option<u16>;

    fn take_poi(&mut self, kinds: &PoiKinds, pos: [i32; 3]);

    fn release_poi(&mut self, at: &GlobalPos);

    fn note_poi_update(&mut self, pos: [i32; 3]);

    fn poi_type_hash(&self, kind: u16) -> i32;

    fn poi_valid_range(&self, kind: u16) -> i32;

    fn path_to_any(&mut self, targets: &[[i32; 3]], reach: i32) -> Option<([i32; 3], bool)>;

    fn path_reaches_for(&mut self, other: i32, target: [i32; 3], accuracy: i32) -> bool;

    fn bed_occupied(&self, pos: [i32; 3]) -> Option<bool>;

    fn villager_sleeping_in(&self, pos: [i32; 3]) -> bool;

    fn entity_event(&mut self, entity: i32, event: u8);
}
