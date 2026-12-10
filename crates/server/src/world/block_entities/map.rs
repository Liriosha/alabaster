use calcite_java::{JavaHash, OpenHashMap, grown_capacity, hash_map_order_in, new_set_capacity};

use super::{BlockEntity, Pos};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockPosKey(pub Pos);

impl JavaHash for BlockPosKey {
    fn java_hash(&self) -> i32 {
        let [x, y, z] = self.0;
        y.wrapping_add(z.wrapping_mul(31))
            .wrapping_mul(31)
            .wrapping_add(x)
    }
}

#[derive(Default)]
pub struct BlockEntities {
    map: OpenHashMap<BlockPosKey, BlockEntity>,
}

impl BlockEntities {
    pub fn get(&self, pos: Pos) -> Option<&BlockEntity> {
        self.map.get(&BlockPosKey(pos))
    }

    pub fn get_mut(&mut self, pos: Pos) -> Option<&mut BlockEntity> {
        self.map.get_mut(&BlockPosKey(pos))
    }

    pub fn insert(&mut self, entity: BlockEntity) {
        self.map.insert(BlockPosKey(entity.pos), entity);
    }

    pub fn remove(&mut self, pos: Pos) -> Option<BlockEntity> {
        self.map.remove(&BlockPosKey(pos))
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &BlockEntity> {
        self.map.values()
    }

    pub fn in_save_order(&self) -> Vec<&BlockEntity> {
        let entities: Vec<&BlockEntity> = self.map.values().collect();
        let hashes: Vec<i32> = entities
            .iter()
            .map(|entity| BlockPosKey(entity.pos).java_hash())
            .collect();
        let capacity = grown_capacity(new_set_capacity(), entities.len());
        hash_map_order_in(&hashes, capacity)
            .into_iter()
            .map(|index| entities[index])
            .collect()
    }
}
