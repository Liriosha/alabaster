use calcite_ai::brain::mobs::villager::{RaidGlance, RaidView};
use calcite_items::ItemStack;
use calcite_nbt::{Compound, Tag};
use calcite_random::RandomSource;
use calcite_world::HeightmapKind;

use super::view::MobCtx;
use super::voice::{Voicing, base_pitch, sound_effect, sound_id};
use crate::game::entities::tick::Effect;
use crate::world::raids::Raid;

const CELEBRATE: &str = "minecraft:entity.villager.celebrate";
const ROCKET: &str = "minecraft:firework_rocket";
const FIREWORKS: &str = "minecraft:fireworks";
const BURST: &str = "burst";
const NEUTRAL: i32 = 6;
const VOLUME: f32 = 1.0;
const CHECK_CHANCE: i32 = 100;
const RAID_EVENT: u8 = 42;

fn glance(id: i32, raid: &Raid) -> RaidGlance {
    RaidGlance {
        id,
        active: raid.active,
        first_wave_spawned: raid.has_first_wave_spawned(),
        between_waves: raid.is_between_waves(),
        victory: raid.is_victory(),
        loss: raid.is_loss(),
        stopped: raid.is_stopped(),
    }
}

fn firework(color: i32, flight_duration: i32) -> Option<ItemStack> {
    let mut explosion = Compound::new();
    explosion.insert("shape".to_owned(), Tag::String(BURST.to_owned()));
    explosion.insert("colors".to_owned(), Tag::IntArray(vec![color]));
    let mut fireworks = Compound::new();
    fireworks.insert(
        "flight_duration".to_owned(),
        Tag::Byte(flight_duration as i8),
    );
    fireworks.insert(
        "explosions".to_owned(),
        Tag::List(vec![Tag::Compound(explosion)]),
    );
    let mut components = Compound::new();
    components.insert(FIREWORKS.to_owned(), Tag::Compound(fireworks));
    let mut stack = Compound::new();
    stack.insert("id".to_owned(), Tag::String(ROCKET.to_owned()));
    stack.insert("count".to_owned(), Tag::Int(1));
    stack.insert("components".to_owned(), Tag::Compound(components));
    ItemStack::decode(&Tag::Compound(stack))
}

impl RaidView for MobCtx<'_> {
    fn raid_glance(&self, block: [i32; 3]) -> Option<RaidGlance> {
        let raids = &self.me.world.levels[self.me.level].raids;
        let id = raids.raid_at(block)?;
        raids.get(id).map(|raid| glance(id, raid))
    }

    fn raid_by_id(&self, id: i32) -> Option<RaidGlance> {
        self.me.world.levels[self.me.level]
            .raids
            .get(id)
            .map(|raid| glance(id, raid))
    }

    fn can_see_sky(&self, block: [i32; 3]) -> bool {
        self.me.world.levels[self.me.level].can_see_sky(block)
    }

    fn motion_blocking_height(&self, x: i32, z: i32) -> i32 {
        self.me.world.levels[self.me.level].height(HeightmapKind::MotionBlocking, x, z)
    }

    fn feet_y(&self) -> f64 {
        self.me.body.position[1]
    }

    fn play_celebrate_sound(&mut self) {
        let voicing = Voicing {
            volume: VOLUME,
            baby: self.baby,
            pitch: base_pitch(self.baby),
            source: NEUTRAL,
            pitch_scale: 1.0,
        };
        self.effects.extend(sound_effect(
            self.data,
            self.random,
            self.me.body.position,
            sound_id(CELEBRATE),
            &voicing,
        ));
    }

    fn launch_firework(&mut self, color: i32, flight_duration: i32) {
        if let Some(stack) = firework(
            calcite_data::firework_color(color as usize),
            flight_duration,
        ) {
            self.effects.push(Effect::LaunchFirework(
                Box::new(stack),
                self.me.body.position,
            ));
        }
    }
}

pub fn raid_check(ctx: &mut MobCtx<'_>) {
    if ctx.random.next_int_bounded(CHECK_CHANCE) != 0 {
        return;
    }
    let raids = &ctx.me.world.levels[ctx.me.level].raids;
    let block = ctx.me.body.block_position();
    if raids
        .raid_at(block)
        .and_then(|id| raids.get(id))
        .is_some_and(|raid| raid.active && !raid.is_over())
    {
        ctx.effects
            .push(Effect::ToTrackers(calcite_protocol::play::entity_event(
                ctx.id, RAID_EVENT,
            )));
    }
}
