use calcite_nbt::{Compound, Tag};
use calcite_random::RandomSource;

use crate::game::entities::insecure_uuid;
use crate::messages::ConnectionId;
use crate::world::boss_event::{BossEvent, CREATE_WORLD_FOG, PLAY_BOSS_MUSIC, ServerBossEvent};

const PINK: i32 = 0;
const PROGRESS: i32 = 0;
const DRAGON_NAME: &str = "entity.minecraft.ender_dragon";

pub type DragonBar = ServerBossEvent<ConnectionId>;

pub fn dragon_bar(random: &mut impl RandomSource) -> DragonBar {
    let mut name = Compound::new();
    name.insert("translate".to_owned(), Tag::String(DRAGON_NAME.to_owned()));
    let uuid = insecure_uuid(random);
    ServerBossEvent::new(BossEvent::new(
        uuid,
        Tag::Compound(name.into_java_order()),
        PINK,
        PROGRESS,
        PLAY_BOSS_MUSIC | CREATE_WORLD_FOG,
    ))
}
