use calcite_loot::Escaped;

use super::Game;

#[derive(Default)]
pub struct LootTrap {
    pub armed: bool,
    pub thrown: Option<Escaped>,
}

impl Game {
    pub(in crate::game) fn trapping_loot<T>(
        &mut self,
        act: impl FnOnce(&mut Game) -> T,
    ) -> Result<T, Escaped> {
        let outer = std::mem::replace(&mut self.loot_trap.armed, true);
        let result = act(self);
        self.loot_trap.armed = outer;
        match self.loot_trap.thrown.take() {
            Some(escaped) => Err(escaped),
            None => Ok(result),
        }
    }
}
