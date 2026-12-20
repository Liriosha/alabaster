use calcite_ai::{GuardianView, Home, Kin};
use calcite_data::entity_data_ids::GUARDIAN_DATA_ID_ATTACK_TARGET;
use calcite_protocol::play::{self, EntityValue};

use super::super::state;
use super::super::view::{MobCtx, entity_glimpse};
use super::super::visibility::visibility_percent;
use super::{ELDER_GUARDIAN, GUARDIAN, life};
use crate::game::entities::data::SILENT;
use crate::game::entities::tick::Effect;

const ATTACK_EVENT: u8 = 21;
const HARD: u8 = 3;

impl MobCtx<'_> {
    fn silent(&self) -> bool {
        self.data.boolean(SILENT)
    }
}

impl GuardianView for MobCtx<'_> {
    fn elder(&self) -> bool {
        self.guardian
            .as_deref()
            .is_some_and(|guardian| guardian.elder)
    }

    fn attack_duration(&self) -> i32 {
        self.guardian
            .as_deref()
            .map_or(0, super::Guardian::attack_duration)
    }

    fn set_active_attack_target(&mut self, target: i32) {
        self.synched
            .push((GUARDIAN_DATA_ID_ATTACK_TARGET, EntityValue::Int(target)));
    }

    fn announce_attack(&mut self) {
        if !self.silent() {
            self.effects.push(Effect::ToTrackers(play::entity_event(
                self.id,
                ATTACK_EVENT,
            )));
        }
    }

    fn hard(&self) -> bool {
        self.me.world.difficulty == HARD
    }

    fn fire_laser(&mut self, target: i32, magic_damage: f32) {
        let mut attack = self.melee_attack(target);
        attack.laser = Some(magic_damage);
        self.strike(Effect::Attack(Box::new(attack)));
    }

    fn need_sync(&mut self) {
        self.me.body.needs_sync = true;
    }

    fn trigger_stroll(&mut self) {
        if let Some(guardian) = self.guardian.as_deref_mut() {
            guardian.stroll_triggered = true;
        }
    }

    fn take_stroll_trigger(&mut self) -> bool {
        self.guardian
            .as_deref_mut()
            .is_some_and(|guardian| std::mem::take(&mut guardian.stroll_triggered))
    }

    fn guardians_nearby(&self, inflate: [f64; 3]) -> Vec<Kin> {
        let area = self.nearby_box(inflate);
        self.store
            .search(&area)
            .into_iter()
            .filter_map(|id| self.store.get(id))
            .filter(|entity| matches!(entity.definition().name, GUARDIAN | ELDER_GUARDIAN))
            .filter_map(|entity| {
                let mob = state(entity)?;
                let glimpse = entity_glimpse(entity);
                Some(Kin {
                    glimpse,
                    seen_by_anyone: glimpse.alive,
                    visibility: visibility_percent(entity, mob, Some(self.kind)),
                })
            })
            .collect()
    }
}

pub fn custom_server_ai_step(ctx: &mut MobCtx<'_>) {
    let Some(guardian) = ctx.guardian.as_deref() else {
        return;
    };
    if life::curse(guardian, ctx.tick_count, ctx.id) {
        let silent = ctx.silent();
        ctx.effects
            .push(Effect::ElderCurse(ctx.me.body.position, silent));
    }
    if guardian.elder && ctx.home.is_none() {
        let center = ctx.me.body.position.map(|axis| axis.floor() as i32);
        ctx.home = Some(Home {
            center,
            radius: life::home_radius(),
        });
    }
}
