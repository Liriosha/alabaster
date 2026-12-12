use calcite_ai::brain::behaviors::{JumpSound, JumperView, RamView, java_shuffle};
use calcite_ai::brain::keys::{
    LONG_JUMP_COOLDOWN_TICKS, LONG_JUMP_MID_JUMP, RAM_COOLDOWN_TICKS, RAM_TARGET,
};
use calcite_ai::brain::{BrainBody, BrainView, Seer};
use calcite_ai::{CombatTargeting, Combatant, Controlled};
use calcite_random::RandomSource;

use calcite_ai::brain::mobs::frog::{LONG_JUMPING_POSE, STANDING_POSE};

use super::brain::PIG_KIND;
use super::world::{World, bits64};

const JUMP_STRENGTH: f64 = 0.42;
const GRAVITY: f64 = 0.08;
const PIG_SIZE: f32 = 0.9;
const FROG_SIZE: f32 = 0.5;
const LONG_JUMP_SCALE: f32 = 0.7;
const PATH_ODDS: i32 = 5;
const SOUND_VOLUME: f32 = 1.0;
const LANDING_VOLUME: f32 = 2.0;
const SOUND_PITCH: f32 = 1.0;

impl World {
    pub(super) fn sound(&mut self, name: &str, volume: f32, pitch: f32) {
        self.events.push(format!(
            "sound {name} {} {}",
            volume.to_bits() as i32,
            pitch.to_bits() as i32
        ));
    }

    fn voice_pitch(&mut self) -> f32 {
        let base = if BrainBody::baby(self) { 1.5 } else { 1.0 };
        let random = &mut self.random;
        (random.next_float() - random.next_float()) * 0.2 + base
    }

    pub(super) fn pig_combatant(&self, id: i32) -> Option<Combatant> {
        let living = self.living(id)?;
        Some(Combatant {
            glimpse: living.glimpse,
            seen_by_anyone: living.seen_by_anyone,
            seen_as_enemy: living.seen_by_anyone,
            visibility: living.visibility,
            player: living.kind != PIG_KIND,
            creative_or_spectator: living.spectator,
            baby: living.baby,
            in_water: false,
            tame: false,
        })
    }
}

pub fn ram_targetable(world: &mut World, id: i32) -> bool {
    let Some(target) = world.pig_combatant(id) else {
        return false;
    };
    CombatTargeting::new().test(world, &target, |target| !target.player)
}

impl JumperView for World {
    fn on_honey(&self) -> bool {
        false
    }

    fn jump_strength(&self) -> f64 {
        JUMP_STRENGTH
    }

    fn jump_boost_power(&self) -> f32 {
        self.thinking.jump_boost
    }

    fn gravity(&self) -> f64 {
        if self.body.no_gravity { 0.0 } else { GRAVITY }
    }

    fn set_delta_movement(&mut self, delta: [f64; 3]) {
        self.body.delta = delta;
    }

    fn set_discard_friction(&mut self, discard: bool) {
        self.events.push(format!("friction {discard}"));
    }

    fn set_long_jumping(&mut self, long_jumping: bool) {
        let pose = if long_jumping {
            "LONG_JUMPING"
        } else {
            "STANDING"
        };
        self.thinking.pond.pose = if long_jumping {
            LONG_JUMPING_POSE
        } else {
            STANDING_POSE
        };
        self.events.push(format!("pose {pose}"));
    }

    fn long_jumping_size(&self) -> [f32; 2] {
        if self.thinking.pond.on {
            return [FROG_SIZE, FROG_SIZE];
        }
        [PIG_SIZE * LONG_JUMP_SCALE, PIG_SIZE * LONG_JUMP_SCALE]
    }

    fn no_collision(&self, [min_x, min_y, min_z, max_x, max_y, max_z]: [f64; 6]) -> bool {
        for x in min_x.floor() as i32..=max_x.floor() as i32 {
            for y in min_y.floor() as i32..=max_y.floor() as i32 {
                for z in min_z.floor() as i32..=max_z.floor() as i32 {
                    let [low_x, low_y, low_z] = [x, y, z].map(f64::from);
                    let touches = min_x < low_x + 1.0
                        && max_x > low_x
                        && min_y < low_y + 1.0
                        && max_y > low_y
                        && min_z < low_z + 1.0
                        && max_z > low_z;
                    if self.stone([x, y, z]) && touches {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn solid_render(&self, block: [i32; 3]) -> bool {
        self.stone(block)
    }

    fn path_with_length(
        &mut self,
        [x, y, z]: [i32; 3],
        accuracy: i32,
        max_length: i32,
    ) -> Option<bool> {
        let found = self.script.next_int_bounded(PATH_ODDS) != 0;
        self.events.push(format!(
            "createPath {x} {y} {z} {accuracy} {max_length} {found}"
        ));
        found.then_some(self.thinking.reaches)
    }

    fn play_jump_sound(&mut self, sound: JumpSound) {
        if self.thinking.pond.on {
            return super::frog::play_jump_sound(self, sound);
        }
        match sound {
            JumpSound::Takeoff => self.sound("entity.goat.long_jump", SOUND_VOLUME, SOUND_PITCH),
            JumpSound::Landing => self.sound("entity.goat.step", LANDING_VOLUME, SOUND_PITCH),
        }
    }

    fn shuffle_angles(&mut self, angles: &mut [i32]) {
        java_shuffle(angles, &mut self.thinking.shuffle);
    }

    fn prefers_jump_to(&self, block: [i32; 3]) -> bool {
        self.thinking.pond.lily(block)
    }
}

impl RamView for World {
    fn broadcast_event(&mut self, event: u8) {
        self.events.push(format!("event {event}"));
    }

    fn play_prepare_ram_sound(&mut self) {
        let pitch = self.voice_pitch();
        self.sound("entity.goat.prepare_ram", SOUND_VOLUME, pitch);
    }
}

fn vector([x, y, z]: [f64; 3]) -> String {
    format!("{},{},{}", bits64(x), bits64(y), bits64(z))
}

pub fn leaps(world: &World) -> String {
    let memories = world.memories();
    let numbered = |value: Option<i32>| value.map_or("-".to_owned(), |value| value.to_string());
    format!(
        " jumpcool={} mid={} ramcool={} ram={} active={} delta={}",
        numbered(memories.get_copy(LONG_JUMP_COOLDOWN_TICKS)),
        memories
            .get_copy(LONG_JUMP_MID_JUMP)
            .map_or("-".to_owned(), |mid| mid.to_string()),
        numbered(memories.get_copy(RAM_COOLDOWN_TICKS)),
        memories.get_copy(RAM_TARGET).map_or("-".to_owned(), vector),
        world
            .mind()
            .active_non_core_activity()
            .map_or("-", |activity| activity.name()),
        vector(world.body.delta_movement()),
    )
}
