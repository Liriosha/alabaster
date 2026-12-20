use crate::brain::Activity;
use crate::brain::behavior::BrainView;
use crate::brain::behaviors::entity_tracker;
use crate::brain::keys::{LIKED_NOTEBLOCK, LIKED_NOTEBLOCK_COOLDOWN_TICKS, LIKED_PLAYER};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{GlobalPos, Memories, PositionTracker};
use crate::brain::view::BrainMob;
use crate::controls::Controlled;

pub const IDLE_SPEED: f32 = 1.0;
pub const DEPOSIT_SPEED: f32 = 2.25;
pub const RETRIEVE_SPEED: f32 = 1.75;
pub const PANIC_SPEED: f32 = 2.5;
pub const SWIM_CHANCE: f32 = 0.8;
pub const CLOSE_ENOUGH_TO_TARGET: i32 = 4;
pub const TOO_FAR_FROM_TARGET: i32 = 16;
pub const MAX_LOOK_DISTANCE: f32 = 6.0;
pub const WAIT_DURATION: (i32, i32) = (30, 60);
pub const LOOK_INTERVAL: (i32, i32) = (30, 60);
pub const NOTEBLOCK_MEMORY_TIME: i32 = 600;
pub const WANTED_ITEM_DISTANCE: i32 = 32;
pub const GIVE_ITEM_TIMEOUT: i32 = 20;
pub const PICKUP_COOLDOWN: i32 = 60;
pub const LOOK_WALK_CLOSE_ENOUGH: i32 = 3;
pub const THROW_VELOCITY: [f64; 3] = [0.2_f32 as f64, 0.3_f32 as f64, 0.2_f32 as f64];
pub const THROW_HAND_DROP: f32 = 0.2;
pub const MAX_NOTEBLOCK_DISTANCE: i32 = 1024;
pub const LIKED_PLAYER_RANGE: f64 = 64.0;
pub const THROW_SOUND_PERIOD: i64 = 7;
pub const THROW_SOUND_CHANCE: f64 = 0.9;
pub const THROW_SOUND_PITCHES: [f32; 16] = [
    0.5625, 0.625, 0.75, 0.9375, 1.0, 1.0, 1.125, 1.25, 1.5, 1.875, 2.0, 2.25, 2.5, 3.0, 3.75, 4.0,
];

pub trait AllayView: BrainMob {
    fn note_block_at(&self, pos: [i32; 3]) -> bool;

    fn player_in_level(&self, uuid: u128) -> Option<(i32, [f64; 3], bool)>;

    fn has_item_to_throw(&self) -> bool;
}

pub fn update_activity<C: BrainView>(mob: &mut C) {
    mob.mind_mut()
        .set_active_activity_to_first_valid(&[Activity::Idle]);
}

pub fn hear_noteblock(memories: &mut Memories, dimension: &str, pos: [i32; 3]) {
    let heard = GlobalPos {
        dimension: dimension.to_owned(),
        pos,
    };
    let first = match memories.get(LIKED_NOTEBLOCK) {
        None => true,
        Some(liked) if *liked == heard => false,
        Some(_) => return,
    };
    if first {
        memories.set(LIKED_NOTEBLOCK, heard);
    }
    memories.set(LIKED_NOTEBLOCK_COOLDOWN_TICKS, NOTEBLOCK_MEMORY_TIME);
}

pub fn close_enough(liked: &GlobalPos, dimension: &str, [x, y, z]: [i32; 3], max: i32) -> bool {
    let [lx, ly, lz] = liked.pos;
    let chessboard = (lx - x).abs().max((ly - y).abs()).max((lz - z).abs());
    liked.dimension == dimension && chessboard <= max
}

fn deposits_at_noteblock<C: AllayView>(mob: &C, liked: &GlobalPos) -> bool {
    let block = mob.body().position().map(|axis| axis.floor() as i32);
    close_enough(liked, &mob.dimension(), block, MAX_NOTEBLOCK_DISTANCE)
        && mob.note_block_at(liked.pos)
        && mob.memories().has(MemoryKind::LikedNoteblockCooldownTicks)
}

pub fn deposit_position<C: AllayView>(mob: &mut C) -> Option<PositionTracker> {
    if let Some(liked) = mob.memories().get(LIKED_NOTEBLOCK).cloned() {
        if deposits_at_noteblock(mob, &liked) {
            let [x, y, z] = liked.pos;
            return Some(PositionTracker::Block([x, y + 1, z]));
        }
        mob.memories_mut().erase(MemoryKind::LikedNoteblock);
    }
    liked_player(mob).map(|id| entity_tracker(id, true))
}

pub fn liked_player<C: AllayView>(mob: &C) -> Option<i32> {
    let uuid = mob.memories().get_copy(LIKED_PLAYER)?;
    let (id, position, plays) = mob.player_in_level(uuid)?;
    let [x, y, z] = mob.body().position();
    let [dx, dy, dz] = [position[0] - x, position[1] - y, position[2] - z];
    (plays && dx * dx + dy * dy + dz * dz < LIKED_PLAYER_RANGE * LIKED_PLAYER_RANGE).then_some(id)
}

pub fn has_wanted_item<C: BrainView>(mob: &C) -> bool {
    mob.memories().has(MemoryKind::NearestVisibleWantedItem)
}

pub fn lacks_wanted_item<C: BrainView>(mob: &C) -> bool {
    !has_wanted_item(mob)
}
