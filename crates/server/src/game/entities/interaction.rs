use calcite_codec::{self as codec, DataResult, Fields};
use calcite_data::damage_type_ids::GENERIC;
use calcite_data::entity_data_ids::{
    INTERACTION_DATA_HEIGHT_ID, INTERACTION_DATA_RESPONSE_ID, INTERACTION_DATA_WIDTH_ID,
};
use calcite_nbt::{Compound, Tag};
use calcite_protocol::play::EntityValue;

use super::entity::{Behavior, Entity};
use super::load_codecs::uuid;
use crate::game::Game;
use crate::game::commands::Target;
use crate::game::play::{DamageSource, Hurt};
use crate::game::value_input::Input;
use crate::messages::ConnectionId;
use crate::physics::Dimensions;

pub const INTERACTION: &str = "minecraft:interaction";
const WIDTH: u8 = INTERACTION_DATA_WIDTH_ID;
const HEIGHT: u8 = INTERACTION_DATA_HEIGHT_ID;
const RESPONSE: u8 = INTERACTION_DATA_RESPONSE_ID;
const DEFAULT_SIZE: f32 = 1.0;
const EYE_HEIGHT_SCALE: f32 = 0.85;
const TRIGGER_DAMAGE: f32 = 1.0;

#[derive(Clone, Copy)]
pub struct PlayerAction {
    pub player: u128,
    pub timestamp: i64,
}

#[derive(Default)]
pub struct InteractionState {
    pub attack: Option<PlayerAction>,
    pub interaction: Option<PlayerAction>,
}

impl InteractionState {
    pub fn new() -> InteractionState {
        InteractionState::default()
    }
}

pub fn state(entity: &Entity) -> Option<&InteractionState> {
    match &entity.behavior {
        Behavior::Interaction(interaction) => Some(interaction),
        _ => None,
    }
}

fn state_mut(entity: &mut Entity) -> Option<&mut InteractionState> {
    match &mut entity.behavior {
        Behavior::Interaction(interaction) => Some(interaction),
        _ => None,
    }
}

fn float(entity: &Entity, slot: u8) -> f32 {
    match entity.data.get(slot) {
        EntityValue::Float(value) => *value,
        _ => DEFAULT_SIZE,
    }
}

pub fn responds(entity: &Entity) -> bool {
    entity.data.boolean(RESPONSE)
}

pub fn dimensions(entity: &Entity) -> Dimensions {
    let height = float(entity, HEIGHT);
    Dimensions {
        width: float(entity, WIDTH),
        height,
        eye_height: height * EYE_HEIGHT_SCALE,
    }
}

pub fn attacked(entity: &mut Entity, player: u128, game_time: i64) {
    if let Some(interaction) = state_mut(entity) {
        interaction.attack = Some(PlayerAction {
            player,
            timestamp: game_time,
        });
    }
}

pub fn used(entity: &mut Entity, player: u128, game_time: i64) {
    if let Some(interaction) = state_mut(entity) {
        interaction.interaction = Some(PlayerAction {
            player,
            timestamp: game_time,
        });
    }
}

fn player_action(tag: &Tag) -> DataResult<'_, PlayerAction> {
    codec::map(tag).flat_map(|map| {
        let mut fields = Fields::new();
        let player = fields.take(codec::field(map, "player", uuid));
        let timestamp = fields.take(codec::field(map, "timestamp", codec::long));
        fields.finish(|| {
            Some(PlayerAction {
                player: player?,
                timestamp: timestamp?,
            })
        })
    })
}

fn encode_action(action: &PlayerAction) -> Tag {
    let mut tag = Compound::new();
    tag.insert("player".to_owned(), Tag::from_uuid(action.player));
    tag.insert("timestamp".to_owned(), Tag::Long(action.timestamp));
    Tag::Compound(tag)
}

pub fn load(entity: &mut Entity, input: &mut Input) {
    let width = input.float_or("width", DEFAULT_SIZE);
    entity.data.set(WIDTH, EntityValue::Float(width));
    let height = input.float_or("height", DEFAULT_SIZE);
    entity.data.set(HEIGHT, EntityValue::Float(height));
    let attack = input.read("attack", player_action);
    let interaction = input.read("interaction", player_action);
    if let Some(state) = state_mut(entity) {
        state.attack = attack;
        state.interaction = interaction;
    }
    let response = input.boolean_or("response", false);
    entity.data.set(RESPONSE, EntityValue::Bool(response));
}

pub fn save(entity: &Entity, put: &mut dyn FnMut(&str, Tag)) {
    put("width", Tag::from_float(float(entity, WIDTH)));
    put("height", Tag::from_float(float(entity, HEIGHT)));
    if let Some(state) = state(entity) {
        if let Some(attack) = &state.attack {
            put("attack", encode_action(attack));
        }
        if let Some(interaction) = &state.interaction {
            put("interaction", encode_action(interaction));
        }
    }
    put("response", Tag::Byte(i8::from(responds(entity))));
}

impl Game {
    pub(in crate::game) fn skip_attack_interaction(
        &mut self,
        origin: ConnectionId,
        level: usize,
        target: i32,
    ) -> bool {
        let Some(player) = self.player(origin).map(|player| player.profile.id) else {
            return false;
        };
        let game_time = self.shared.world.levels[level].game_time();
        let Some(entity) = self.entities[level]
            .get_mut(target)
            .filter(|entity| state(entity).is_some())
        else {
            return false;
        };
        attacked(entity, player, game_time);
        let skips = !responds(entity);
        let victim = self.loot_facts(Target::Entity(level, target));
        let hurt = Hurt {
            dealt: TRIGGER_DAMAGE,
            taken: TRIGGER_DAMAGE,
            blocked: false,
            blow: DamageSource::of(GENERIC.get()).blow(),
        };
        self.player_suffers(origin, |player, arena| {
            player.trigger_player_hurt_entity(&hurt, victim.as_ref(), arena)
        });
        skips
    }

    pub(in crate::game) fn interaction_player(&self, level: usize, uuid: u128) -> Option<Target> {
        self.in_game()
            .find(|(_, player)| player.level_index() == level && player.profile.id == uuid)
            .map(|(connection, _)| Target::Player(connection))
    }
}
