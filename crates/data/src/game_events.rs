use crate::generated::{GAME_EVENTS, RESONANCE_EVENTS};
use crate::registries::registry;

const GAME_EVENT_REGISTRY: &str = "minecraft:game_event";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GameEvent(u16);

impl GameEvent {
    pub fn from_name(name: &str) -> Option<GameEvent> {
        let id = registry(GAME_EVENT_REGISTRY)?.id_of(name)?;
        Some(GameEvent(u16::try_from(id).ok()?))
    }

    pub fn named(name: &str) -> GameEvent {
        GameEvent::from_name(name).unwrap_or_else(|| panic!("{name} is a vanilla game event"))
    }

    pub fn id(self) -> u16 {
        self.0
    }

    pub fn from_id(id: u16) -> Option<GameEvent> {
        GAME_EVENTS.get(usize::from(id)).map(|_| GameEvent(id))
    }

    pub fn name(self) -> &'static str {
        registry(GAME_EVENT_REGISTRY)
            .and_then(|events| events.name_of(usize::from(self.0)))
            .unwrap_or("minecraft:block_activate")
    }

    pub fn notification_radius(self) -> i32 {
        GAME_EVENTS[usize::from(self.0)].0
    }

    pub fn vibration_frequency(self) -> i32 {
        GAME_EVENTS[usize::from(self.0)].1
    }

    pub fn resonance(frequency: i32) -> Option<GameEvent> {
        let index = usize::try_from(frequency.checked_sub(1)?).ok()?;
        RESONANCE_EVENTS.get(index).map(|&id| GameEvent(id))
    }
}
