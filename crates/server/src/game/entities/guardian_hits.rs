use calcite_data::damage_type_ids::{INDIRECT_MAGIC, THORNS};
use calcite_data::effect_ids::MINING_FATIGUE;
use calcite_java::uuid::uuid_to_string;
use calcite_protocol::play;

use super::Member;
use super::mob::{self, MobAttack};
use crate::game::Game;
use crate::game::commands::Target;
use crate::game::play::{DamageSource, EffectInstance};
use crate::messages::ConnectionId;

const CURSE_RADIUS: f64 = 50.0;
const CURSE_TICKS: i32 = 6000;
const CURSE_AMPLIFIER: i32 = 2;
const CURSE_DISPLAY_LIMIT: i32 = 1200;
const ELDER_EFFECT_EVENT: u8 = 10;
const SURVIVAL: u8 = 0;
const ADVENTURE: u8 = 2;

impl Game {
    fn guardian_source(&self, level: usize, guardian: i32, kind: usize) -> Option<DamageSource> {
        let culprit = self.mob_culprit(level, guardian)?;
        Some(DamageSource {
            kind,
            causing: Some(culprit.clone()),
            direct: Some(culprit),
            position: None,
            projectile_motion: None,
            burning_arrow: None,
        })
    }

    fn member_of(&self, level: usize, id: i32) -> Member {
        self.entities[level]
            .player_connection(id)
            .map_or(Member::Entity(id), Member::Player)
    }

    pub(super) fn guardian_thorns(&mut self, level: usize, guardian: i32, attacker: i32) {
        let Some(source) = self.guardian_source(level, guardian, THORNS.get()) else {
            return;
        };
        let member = self.member_of(level, attacker);
        self.hurt_member(level, member, &source, mob::THORNS_DAMAGE);
    }

    pub(super) fn guardian_laser(
        &mut self,
        level: usize,
        guardian: i32,
        attack: &MobAttack,
        damage: f32,
    ) {
        if let Some(source) = self.guardian_source(level, guardian, INDIRECT_MAGIC.get()) {
            let member = self.member_of(level, attack.target);
            self.hurt_member(level, member, &source, damage);
        }
    }

    fn cursed(
        &self,
        connection: ConnectionId,
        position: [f64; 3],
        elder_team: Option<&str>,
    ) -> bool {
        let Some(player) = self.player(connection) else {
            return false;
        };
        let allied = elder_team.is_some_and(|team| {
            self.scoreboard
                .team_of(player.profile_name())
                .is_some_and(|theirs| theirs.name == team)
        });
        let [x, y, z] = player.position();
        let distance =
            (x - position[0]).powi(2) + (y - position[1]).powi(2) + (z - position[2]).powi(2);
        let fresh = player.effect(MINING_FATIGUE).is_none_or(|active| {
            active.amplifier < CURSE_AMPLIFIER
                || !active.is_infinite() && active.duration < CURSE_DISPLAY_LIMIT
        });
        matches!(player.game_mode, SURVIVAL | ADVENTURE)
            && !allied
            && distance < CURSE_RADIUS * CURSE_RADIUS
            && fresh
    }

    pub(super) fn elder_curse(
        &mut self,
        level: usize,
        elder: i32,
        position: [f64; 3],
        silent: bool,
    ) {
        let elder_team = self.entities[level]
            .get(elder)
            .and_then(|entity| self.scoreboard.team_of(&uuid_to_string(entity.uuid)))
            .map(|team| team.name.clone());
        let players: Vec<ConnectionId> = self
            .level_players(level)
            .into_iter()
            .filter(|&connection| self.cursed(connection, position, elder_team.as_deref()))
            .collect();
        for &connection in &players {
            self.add_member_effect(
                level,
                Member::Player(connection),
                EffectInstance::new(MINING_FATIGUE, CURSE_TICKS, CURSE_AMPLIFIER, false, true),
                Some(Target::Entity(level, elder)),
            );
        }
        let packet = play::game_event(ELDER_EFFECT_EVENT, if silent { 0.0 } else { 1.0 });
        for connection in players {
            if let Some(peer) = self.peers.get(&connection) {
                crate::game::send(&peer.commands, packet.clone());
            }
        }
    }
}
