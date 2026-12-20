use calcite_data::BlockState;
use calcite_items::ItemStack;
use calcite_loot::{Enchanted, EntityParams, LootCondition, LootParams};
use calcite_random::LegacyRandom;

use super::Level;

pub struct EnchantedUse {
    pub enchantment: Enchanted,
    pub state: Option<BlockState>,
}

struct Checked<'a> {
    origin: [f64; 3],
    tool: Option<&'a ItemStack>,
    this: Option<&'a EntityParams>,
}

impl Level {
    fn holds_with(
        &self,
        condition: &LootCondition,
        origin: [f64; 3],
        this: Option<&EntityParams>,
        (enchanted, random): (Option<&EnchantedUse>, &mut LegacyRandom),
    ) -> bool {
        self.checked_holds(
            condition,
            &Checked {
                origin,
                tool: None,
                this,
            },
            (enchanted, random),
        )
    }

    fn checked_holds(
        &self,
        condition: &LootCondition,
        checked: &Checked,
        (enchanted, random): (Option<&EnchantedUse>, &mut LegacyRandom),
    ) -> bool {
        let (origin, this) = (checked.origin, checked.this);
        let params = LootParams {
            state: enchanted.and_then(|enchanted| enchanted.state),
            origin,
            tool: checked.tool,
            breaker: false,
            block_entity: None,
            explosion_radius: None,
            entity: this,
            level: self,
            dynamic: &[],
            container: None,
            additional_cost: false,
            enchantment: enchanted.map(|enchanted| enchanted.enchantment),
        };
        crate::uncaught::uncaught(calcite_loot::conditions_hold(
            std::slice::from_ref(condition),
            &params,
            random,
        ))
    }

    pub fn holds(
        &mut self,
        condition: &LootCondition,
        origin: [f64; 3],
        this: Option<&EntityParams>,
    ) -> bool {
        let mut random = self.random.current();
        let held = self.holds_with(condition, origin, this, (None, &mut random));
        *self.random = random;
        held
    }

    pub fn holds_drawing_shared(
        &self,
        condition: &LootCondition,
        origin: [f64; 3],
        this: &EntityParams,
    ) -> bool {
        self.random
            .draw_shared(|random| self.holds_with(condition, origin, Some(this), (None, random)))
    }

    pub fn enchanted_tool_holds(
        &self,
        condition: &LootCondition,
        tool: &ItemStack,
        enchanted: &EnchantedUse,
        random: &mut LegacyRandom,
    ) -> bool {
        self.checked_holds(
            condition,
            &Checked {
                origin: [0.0; 3],
                tool: Some(tool),
                this: None,
            },
            (Some(enchanted), random),
        )
    }

    pub fn enchanted_holds(
        &self,
        condition: &LootCondition,
        origin: [f64; 3],
        this: &EntityParams,
        enchanted: &EnchantedUse,
        random: &mut LegacyRandom,
    ) -> bool {
        self.holds_with(condition, origin, Some(this), (Some(enchanted), random))
    }
}
