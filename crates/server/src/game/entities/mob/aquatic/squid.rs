use calcite_ai::{SquidFleeGoal, SquidMotion, SquidRandomMovementGoal, Surroundings};
use calcite_data::entity_data_ids::GLOW_SQUID_DATA_DARK_TICKS_REMAINING;
use calcite_java::mth;
use calcite_nbt::{Compound, Tag};
use calcite_protocol::play::{self, EntityValue, SimpleParticles};
use calcite_random::{LegacyRandom, RandomSource};

use super::super::MobState;
use super::super::ageable::Ageable;
use super::super::voice::{Voice, Voicing, sound_effect, sound_id};
use super::Parts;
use crate::game::entities::data::SynchedData;
use crate::game::entities::tick::{Effect, particle_id};
use crate::physics::Dimensions;

pub const SQUID: &str = "minecraft:squid";
pub const GLOW_SQUID: &str = "minecraft:glow_squid";
pub const BABY_DIMENSIONS: Dimensions = Dimensions {
    width: 0.5,
    height: 0.5,
    eye_height: 0.37,
};
pub const SOUND_VOLUME: f32 = 0.4;
pub const GRAVITY: f64 = 0.08;
const PULSE_EVENT: u8 = 19;
const DARK_TICKS: i32 = 100;
const DARK_TICKS_KEY: &str = "DarkTicksRemaining";
const INK_PARTICLES: usize = 30;
const INK_SPREAD: f64 = 0.6;
const INK_CENTER: f64 = 0.3;
const INK_REACH: f32 = 2.0;
const ADULT_INK_OFFSET: f32 = 0.3;
const BABY_INK_OFFSET: f32 = 0.1;
const INK_LIFT: f64 = 0.5;
const INK_SPEED: f32 = 0.1;
const GLOW_PARTICLE_DRAWS: usize = 3;

pub struct Squid {
    pub ageable: Ageable,
    pub glows: bool,
    pub motion: SquidMotion,
}

impl Squid {
    pub fn new(glows: bool) -> Squid {
        Squid {
            ageable: Ageable::default(),
            glows,
            motion: SquidMotion::default(),
        }
    }

    pub fn constructed(&mut self, random: &mut LegacyRandom) {
        self.motion = SquidMotion::new(random);
    }

    pub fn voice(&self, voice: Voice) -> Option<u32> {
        let name = match (self.glows, voice) {
            (false, Voice::Ambient) => "minecraft:entity.squid.ambient",
            (false, Voice::Hurt) => "minecraft:entity.squid.hurt",
            (false, Voice::Death) => "minecraft:entity.squid.death",
            (true, Voice::Ambient) => "minecraft:entity.glow_squid.ambient",
            (true, Voice::Hurt) => "minecraft:entity.glow_squid.hurt",
            (true, Voice::Death) => "minecraft:entity.glow_squid.death",
            (_, Voice::Eat | Voice::Step) => return None,
        };
        Some(sound_id(name))
    }

    pub fn class_name(&self) -> &'static str {
        if self.glows { "GlowSquid" } else { "Squid" }
    }

    pub fn save(&self, data: &SynchedData, put: &mut impl FnMut(&str, Tag)) {
        if self.glows {
            put(DARK_TICKS_KEY, Tag::Int(dark_ticks(data)));
        }
    }

    pub fn load(&self, tag: &Compound, data: &mut SynchedData) {
        if self.glows {
            set_dark_ticks(data, tag.int(DARK_TICKS_KEY).unwrap_or(0));
        }
    }

    pub fn ai_step(
        &mut self,
        parts: Parts,
        around: &Surroundings,
        y_body_rot: &mut f32,
        effects: &mut Vec<Effect>,
    ) {
        let stroke = self
            .motion
            .step(parts.random, around, &mut parts.body.delta, y_body_rot);
        if stroke.pulsed {
            effects.push(Effect::ToTrackers(play::entity_event(
                parts.id,
                PULSE_EVENT,
            )));
        }
        if let Some(y_rot) = stroke.y_rot
            && y_rot.is_finite()
        {
            parts.body.rotation[0] = y_rot;
        }
        if !self.glows {
            return;
        }
        let ticks = dark_ticks(parts.data);
        if ticks > 0 {
            set_dark_ticks(parts.data, ticks - 1);
        }
        for _ in 0..GLOW_PARTICLE_DRAWS {
            parts.random.next_double();
        }
    }

    pub fn hurt(
        &self,
        mut parts: Parts,
        voice: &Voicing,
        hurt_by_mob: bool,
        y_body_rot_o: f32,
        effects: &mut Vec<Effect>,
    ) -> bool {
        if !hurt_by_mob {
            return false;
        }
        self.spawn_ink(&mut parts, voice, y_body_rot_o, effects);
        if self.glows {
            set_dark_ticks(parts.data, DARK_TICKS);
        }
        true
    }

    fn spawn_ink(
        &self,
        parts: &mut Parts,
        voice: &Voicing,
        y_body_rot_o: f32,
        effects: &mut Vec<Effect>,
    ) {
        let squirt = if self.glows {
            "minecraft:entity.glow_squid.squirt"
        } else {
            "minecraft:entity.squid.squirt"
        };
        let ink = particle_id(if self.glows {
            "minecraft:glow_squid_ink"
        } else {
            "minecraft:squid_ink"
        });
        let x_rot = self.motion.x_body_rot_o * mth::DEG_TO_RAD;
        let y_rot = -y_body_rot_o * mth::DEG_TO_RAD;
        let position = parts.body.position;
        let random = &mut *parts.random;
        effects.extend(sound_effect(
            parts.data,
            random,
            position,
            sound_id(squirt),
            voice,
        ));
        let center = rotate([0.0, -1.0, 0.0], x_rot, y_rot);
        let at = [
            center[0] + position[0],
            center[1] + position[1] + INK_LIFT,
            center[2] + position[2],
        ];
        let offset = if voice.baby {
            BABY_INK_OFFSET
        } else {
            ADULT_INK_OFFSET
        };
        for _ in 0..INK_PARTICLES {
            let dx = f64::from(random.next_float()) * INK_SPREAD - INK_CENTER;
            let dz = f64::from(random.next_float()) * INK_SPREAD - INK_CENTER;
            let direction = rotate([dx, -1.0, dz], x_rot, y_rot);
            let scale = f64::from(offset + random.next_float() * INK_REACH);
            let spread = direction.map(|axis| (axis * scale) as f32);
            let particles = SimpleParticles {
                particle: ink,
                position: at,
                spread,
                speed: [INK_SPEED; 3],
                count: 0,
            };
            effects.push(Effect::Particles(Box::new(particles)));
        }
    }
}

pub fn register_goals(mob: &mut MobState) {
    let goals = &mut mob.selectors.goals;
    goals.add_goal(0, Box::new(SquidRandomMovementGoal));
    goals.add_goal(1, Box::new(SquidFleeGoal::default()));
}

fn dark_ticks(data: &SynchedData) -> i32 {
    data.int(GLOW_SQUID_DATA_DARK_TICKS_REMAINING)
}

fn set_dark_ticks(data: &mut SynchedData, ticks: i32) {
    data.set(
        GLOW_SQUID_DATA_DARK_TICKS_REMAINING,
        EntityValue::Int(ticks),
    );
}

fn rotate([x, y, z]: [f64; 3], x_rot: f32, y_rot: f32) -> [f64; 3] {
    let (cos, sin) = (
        f64::from(mth::cos(f64::from(x_rot))),
        f64::from(mth::sin(f64::from(x_rot))),
    );
    let (y, z) = (y * cos + z * sin, z * cos - y * sin);
    let (cos, sin) = (
        f64::from(mth::cos(f64::from(y_rot))),
        f64::from(mth::sin(f64::from(y_rot))),
    );
    [x * cos + z * sin, y, z * cos - x * sin]
}
