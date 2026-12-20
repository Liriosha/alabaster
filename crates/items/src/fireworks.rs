use crate::stack::ItemStack;
use crate::value::Value;

const FIREWORKS: &str = "minecraft:fireworks";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fireworks {
    pub flight_duration: i32,
    pub explosions: usize,
}

impl ItemStack {
    pub fn fireworks(&self) -> Option<Fireworks> {
        let fireworks = self.component(FIREWORKS)?;
        let flight_duration = match fireworks.field(0) {
            Value::Int(duration) => *duration,
            _ => 0,
        };
        let explosions = match fireworks.field(1) {
            Value::List(explosions) => explosions.len(),
            _ => 0,
        };
        Some(Fireworks {
            flight_duration,
            explosions,
        })
    }
}
