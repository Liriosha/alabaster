use calcite_ai::Combatant;
use calcite_ai::brain::mobs::warden::{
    SONIC_BOOM_COOLDOWN_TICKS, SonicBoomShot, WardenSound, WardenView, set_sonic_boom_cooldown,
    update_activity,
};
use calcite_data::entity_data_ids::WARDEN_CLIENT_ANGER_LEVEL;
use calcite_protocol::play::EntityValue;

use super::super::view::MobCtx;
use super::Hostile;
use super::warden::{AGITATED_SOUND, AGITATED_VOLUME, Warden};
use super::warden_anger::AngerLevel;
use super::warden_wrath::{
    Surroundings, Wrath, active_anger_of, angry_at, fixed_sound, voiced_sound,
};
use crate::game::entities::data::POSE;
use crate::game::entities::tick::Effect;
use crate::world::interaction::within_border;

const DIG_SOUND: &str = "minecraft:entity.warden.dig";
const EMERGE_SOUND: &str = "minecraft:entity.warden.emerge";
const ROAR_SOUND: &str = "minecraft:entity.warden.roar";
const SNIFF_SOUND: &str = "minecraft:entity.warden.sniff";
const SONIC_CHARGE_SOUND: &str = "minecraft:entity.warden.sonic_charge";
const ATTACK_IMPACT_SOUND: &str = "minecraft:entity.warden.attack_impact";
const SONIC_BOOM_SOUND: &str = "minecraft:entity.warden.sonic_boom";
const SONIC_BOOM_PARTICLE: &str = "minecraft:sonic_boom";
const LOUD: f32 = 5.0;
const ROAR_VOLUME: f32 = 3.0;
const IMPACT_VOLUME: f32 = 10.0;
const LISTENING_VOLUME: f32 = 10.0;
const ATTACK_EVENT: u8 = 4;
const DARKNESS_INTERVAL: i32 = 120;
const ANGER_INTERVAL: i32 = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WardenAct {
    Struck {
        attacker: Option<i32>,
        living: bool,
        direct: bool,
    },
    Boom(SonicBoomShot),
    Darkness,
    Unride,
}

fn surroundings<'a>(ctx: &MobCtx<'a>) -> Surroundings<'a> {
    Surroundings {
        store: ctx.store,
        players: ctx.players,
        world: ctx.me.world,
        level: ctx.me.level,
        warden: ctx.uuid,
    }
}

impl MobCtx<'_> {
    pub(in super::super) fn is_warden(&self) -> bool {
        matches!(self.hostile.as_deref(), Some(Hostile::Warden(_)))
    }

    fn warden_ref(&self) -> Option<&Warden> {
        match self.hostile.as_deref() {
            Some(Hostile::Warden(warden)) => Some(warden),
            _ => None,
        }
    }

    fn wrath(&mut self) -> Wrath<'_> {
        let pose = self.current_pose();
        let around = surroundings(self);
        let Some(Hostile::Warden(warden)) = self.hostile.as_deref_mut() else {
            unreachable!("only wardens feel wrath");
        };
        let memories = &mut self.mind.as_deref_mut().expect("wardens think").memories;
        Wrath {
            warden,
            memories,
            around,
            no_ai: false,
            pose,
        }
    }

    pub(in super::super) fn warden_attack_rule(&self, target: &Combatant) -> Option<bool> {
        self.is_warden()
            .then(|| surroundings(self).can_target(target.glimpse.id))
    }

    pub(in super::super) fn warden_strike(&mut self) {
        if !self.is_warden() {
            return;
        }
        self.effects.push(Effect::EventOf(self.id, ATTACK_EVENT));
        let position = self.me.body.position;
        self.effects.extend(voiced_sound(
            self.data,
            self.random,
            position,
            ATTACK_IMPACT_SOUND,
            IMPACT_VOLUME,
        ));
        if let Some(mind) = self.mind.as_deref_mut() {
            set_sonic_boom_cooldown(&mut mind.memories, SONIC_BOOM_COOLDOWN_TICKS);
        }
    }

    fn fixed_warden_sound(&mut self, name: &str, volume: f32) {
        self.effects
            .extend(fixed_sound(self.data, self.me.body.position, name, volume));
    }
}

impl WardenView for MobCtx<'_> {
    fn pose(&self) -> i32 {
        self.current_pose()
    }

    fn set_pose(&mut self, pose: i32) {
        self.synched.push((POSE, EntityValue::Pose(pose)));
        self.refit_to(super::warden::posed(self.adult_size(), pose));
    }

    fn play_warden_sound(&mut self, sound: WardenSound) {
        match sound {
            WardenSound::Dig => self.fixed_warden_sound(DIG_SOUND, LOUD),
            WardenSound::Agitated => self.fixed_warden_sound(AGITATED_SOUND, AGITATED_VOLUME),
            WardenSound::Emerge => self.fixed_warden_sound(EMERGE_SOUND, LOUD),
            WardenSound::Roar => self.fixed_warden_sound(ROAR_SOUND, ROAR_VOLUME),
            WardenSound::Sniff => self.fixed_warden_sound(SNIFF_SOUND, LOUD),
            WardenSound::SonicCharge => self.fixed_warden_sound(SONIC_CHARGE_SOUND, ROAR_VOLUME),
        }
    }

    fn broadcast_event(&mut self, event: u8) {
        self.effects.push(Effect::EventOf(self.id, event));
    }

    fn on_ground(&self) -> bool {
        self.me.body.on_ground
    }

    fn removed(&self) -> bool {
        self.effects
            .iter()
            .any(|effect| matches!(effect, Effect::Discard))
    }

    fn discard(&mut self) {
        self.effects.push(Effect::Discard);
    }

    fn passenger(&self) -> bool {
        self.passenger
    }

    fn unride(&mut self) {
        self.effects.push(Effect::Warden(WardenAct::Unride));
    }

    fn can_target(&self, id: i32) -> bool {
        surroundings(self).can_target(id)
    }

    fn entity_angry_at(&self) -> Option<i32> {
        let warden = self.warden_ref()?;
        let memories = &self.mind.as_deref()?.memories;
        angry_at(warden, memories, &surroundings(self))
    }

    fn angry(&self) -> bool {
        let (Some(warden), Some(mind)) = (self.warden_ref(), self.mind.as_deref()) else {
            return false;
        };
        AngerLevel::of(active_anger_of(warden, &mind.memories)).angry()
    }

    fn increase_anger_at(&mut self, id: i32, amount: i32, play_sound: bool) {
        let sound = self.wrath().increase_anger_at(Some(id), amount, play_sound);
        if let Some(sound) = sound {
            let position = self.me.body.position;
            self.effects.extend(voiced_sound(
                self.data,
                self.random,
                position,
                sound,
                LISTENING_VOLUME,
            ));
        }
    }

    fn clear_anger(&mut self, id: i32) {
        if let Some(Hostile::Warden(warden)) = self.hostile.as_deref_mut() {
            warden.anger.clear(id);
        }
    }

    fn within_border(&self, block: [i32; 3]) -> bool {
        within_border(&self.me.world.levels[self.me.level].border, block)
    }

    fn dimension_scale(&self) -> f32 {
        self.me.living.applied_scale
    }

    fn closer_than_split(&self, id: i32, horizontal: f64, vertical: f64) -> bool {
        let Some(other) = surroundings(self).position(id) else {
            return false;
        };
        let [x, y, z] = self.me.body.position;
        let (dx, dy, dz) = (other[0] - x, other[1] - y, other[2] - z);
        dx * dx + dz * dz < horizontal * horizontal && dy * dy < vertical * vertical
    }

    fn fire_sonic_boom(&mut self, shot: SonicBoomShot) {
        for step in 1..shot.steps {
            let at =
                std::array::from_fn(|axis| shot.source[axis] + shot.normal[axis] * f64::from(step));
            self.effects.push(Effect::Particle(SONIC_BOOM_PARTICLE, at));
        }
        self.fixed_warden_sound(SONIC_BOOM_SOUND, ROAR_VOLUME);
        self.strike(Effect::Warden(WardenAct::Boom(shot)));
    }
}

pub fn after_brain(ctx: &mut MobCtx<'_>) {
    if ctx.tick_count.wrapping_add(ctx.id) % DARKNESS_INTERVAL == 0 {
        ctx.effects.push(Effect::Warden(WardenAct::Darkness));
    }
    if ctx.tick_count % ANGER_INTERVAL == 0 {
        let around = surroundings(ctx);
        if let Some(Hostile::Warden(warden)) = ctx.hostile.as_deref_mut() {
            warden.anger.tick(&around);
        }
        let anger = ctx.wrath().active_anger();
        ctx.synched
            .push((WARDEN_CLIENT_ANGER_LEVEL, EntityValue::Int(anger)));
    }
    update_activity(ctx);
}
