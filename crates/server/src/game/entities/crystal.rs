use calcite_data::damage_tags::IS_EXPLOSION;
use calcite_data::damage_type_ids::GENERIC;
use calcite_data::data_serializers::OPTIONAL_BLOCK_POS;
use calcite_nbt::Tag;
use calcite_protocol::play::{EntityValue, pack_position, unpack_block_position};

use super::data::{SILENT, SynchedData};
use super::entity::{Behavior, Entity};
use super::load_codecs::block_pos;
use super::tick::Effect;
use crate::game::Game;
use crate::game::explosion::{Explosion, Interaction, Source};
use crate::game::play::DamageSource;
use crate::game::value_input::Input;
use crate::world::World;
use crate::world::blocks::UPDATE_ALL;
use crate::world::explosion::Calculator;

const BEAM_TARGET: u8 = 8;
const SHOW_BOTTOM: u8 = 9;
const BLAST_RADIUS: f32 = 6.0;

pub struct CrystalLoss {
    pub id: i32,
    pub uuid: u128,
    pub block: [i32; 3],
    pub culprit: crate::game::play::Culprit,
    pub player: Option<u128>,
}

pub fn load(input: &mut Input, data: &mut SynchedData) {
    let target = input.read("beam_target", block_pos);
    set_beam_target(data, target);
    let show_bottom = input.boolean_or("ShowBottom", true);
    data.set(SHOW_BOTTOM, EntityValue::Bool(show_bottom));
}

pub fn save(data: &SynchedData, put: &mut impl FnMut(&str, Tag)) {
    if let Some([x, y, z]) = beam_target(data) {
        put("beam_target", Tag::IntArray(vec![x, y, z]));
    }
    put("ShowBottom", Tag::Byte(i8::from(data.boolean(SHOW_BOTTOM))));
}

pub fn set_beam_target(data: &mut SynchedData, target: Option<[i32; 3]>) {
    let serializer = i32::from(OPTIONAL_BLOCK_POS);
    let value = match target {
        Some(target) => EntityValue::PresentBlockPos(serializer, pack_position(target)),
        None => EntityValue::Empty(serializer),
    };
    data.set(BEAM_TARGET, value);
}

fn beam_target(data: &SynchedData) -> Option<[i32; 3]> {
    match *data.get(BEAM_TARGET) {
        EntityValue::PresentBlockPos(_, packed) => Some(unpack_block_position(packed)),
        _ => None,
    }
}

pub fn tick(entity: &mut Entity, world: &mut World, level: usize) -> Vec<Effect> {
    let mut effects = Vec::new();
    let position = entity.body.position;
    entity.apply_block_effects(world, level, position, &mut effects);
    entity.handle_portal(world, level, &mut effects);
    let place = &world.levels[level];
    let block = entity.body.block_position();
    if place.dragon_fight.is_some() && place.block(block).is_air() {
        effects.push(Effect::Ignite(block));
    }
    effects
}

pub fn hurt(entity: &mut Entity, source: &DamageSource, invulnerable: bool) -> bool {
    if invulnerable
        || source.causing.as_ref().is_some_and(|causing| {
            calcite_data::entity_types()[causing.kind].name == super::mob::dragon::ENDER_DRAGON
        })
    {
        return false;
    }
    entity.removed = true;
    true
}

pub fn blast(entity: &Entity, source: &DamageSource) -> Option<Explosion> {
    if !matches!(entity.behavior, Behavior::Crystal) || source.is(IS_EXPLOSION) {
        return None;
    }
    Some(Explosion {
        center: entity.body.position,
        radius: BLAST_RADIUS,
        fire: false,
        interaction: Interaction::Block,
        calculator: Calculator::Default,
        source: Some(Source::of(entity)),
        owner: source.causing.as_ref().map(|culprit| culprit.uuid),
        damage: None,
        silent: entity.data.boolean(SILENT),
        wind: None,
        shaped: None,
    })
}

impl Game {
    pub(super) fn ignite_under_crystal(&mut self, level: usize, block: [i32; 3]) {
        let world = &mut self.shared.world.levels[level];
        let fire = world.fire_state(block);
        world.set_block(block, fire, UPDATE_ALL);
        self.send_level_events(level);
    }

    pub(in crate::game) fn discard_hurt(
        &mut self,
        level: usize,
        id: i32,
        blast: Option<Explosion>,
        source: &DamageSource,
    ) {
        let loss = self.crystal_loss(level, id, source);
        self.discard_entity(level, id);
        if let Some(blast) = blast {
            self.explode(level, blast);
        }
        if let Some(loss) = loss {
            self.crystal_destroyed(level, &loss);
        }
    }

    pub(in crate::game) fn crystal_loss(
        &self,
        level: usize,
        id: i32,
        source: &DamageSource,
    ) -> Option<CrystalLoss> {
        let crystal = self.entities[level]
            .get(id)
            .filter(|entity| matches!(entity.behavior, Behavior::Crystal))?;
        Some(CrystalLoss {
            id,
            uuid: crystal.uuid,
            block: crystal.body.block_position(),
            culprit: self.source_culprit(&Source::of(crystal)),
            player: source.player_cause(),
        })
    }

    pub(in crate::game) fn crystal_killed(&mut self, level: usize, id: i32) {
        if let Some(loss) = self.crystal_loss(level, id, &DamageSource::of(GENERIC.get())) {
            self.crystal_destroyed(level, &loss);
        }
    }

    pub(in crate::game) fn aim_crystal(&mut self, level: usize, id: i32, target: Option<[i32; 3]>) {
        if let Some(crystal) = self.entities[level].get_mut(id) {
            set_beam_target(&mut crystal.data, target);
        }
    }
}

pub fn hide_bottom(entity: &mut Entity) {
    entity.data.set(SHOW_BOTTOM, EntityValue::Bool(false));
}
