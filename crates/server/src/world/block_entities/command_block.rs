use calcite_nbt::{Compound, Tag};

use super::base_command::BaseCommandBlock;
use super::bool_or;

const POWERED: &str = "powered";
const CONDITION_MET: &str = "conditionMet";
const AUTO: &str = "auto";

#[derive(Clone, Debug, PartialEq)]
pub struct CommandBlock {
    pub base: BaseCommandBlock,
    pub powered: bool,
    pub condition_met: bool,
    pub auto: bool,
    pub switched_on: bool,
}

impl CommandBlock {
    pub fn new(auto: bool) -> CommandBlock {
        CommandBlock {
            base: BaseCommandBlock::default(),
            powered: false,
            condition_met: false,
            auto,
            switched_on: false,
        }
    }

    pub fn load(tag: &Compound, was_auto: Option<bool>) -> CommandBlock {
        let auto = bool_or(tag, AUTO, false);
        CommandBlock {
            base: BaseCommandBlock::load(tag),
            powered: bool_or(tag, POWERED, false),
            condition_met: bool_or(tag, CONDITION_MET, false),
            auto,
            switched_on: was_auto == Some(false) && auto,
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        self.base.save(tag);
        tag.insert(POWERED.to_owned(), Tag::Byte(i8::from(self.powered)));
        tag.insert(
            CONDITION_MET.to_owned(),
            Tag::Byte(i8::from(self.condition_met)),
        );
        tag.insert(AUTO.to_owned(), Tag::Byte(i8::from(self.auto)));
    }
}
