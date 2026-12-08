use crate::generated::GAME_RULES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameRuleKind {
    Bool { default: bool },
    Int { default: i32, min: i32, max: i32 },
}

#[derive(Debug)]
pub struct GameRuleDefinition {
    pub name: &'static str,
    pub kind: GameRuleKind,
    pub enabled: bool,
    pub features: &'static [&'static str],
}

impl GameRuleDefinition {
    pub fn available_with(&self, features: &[&str]) -> bool {
        self.features
            .iter()
            .all(|feature| features.contains(feature))
    }
}

pub fn game_rules() -> &'static [GameRuleDefinition] {
    &GAME_RULES
}
