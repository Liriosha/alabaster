use crate::stack::ItemStack;
use crate::value::Value;

const SULFUR_CUBE_CONTENT: &str = "minecraft:sulfur_cube_content";

impl ItemStack {
    pub fn sulfur_cube_content(&self) -> Option<ItemStack> {
        self.component(SULFUR_CUBE_CONTENT)
            .map(ItemStack::from_template)
    }

    pub fn set_sulfur_cube_content(&mut self, content: &ItemStack) {
        self.set_component(SULFUR_CUBE_CONTENT, content.to_value());
    }

    pub fn as_template(&self) -> Value {
        self.to_value()
    }
}
