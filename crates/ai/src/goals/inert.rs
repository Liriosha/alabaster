use crate::flags::{Flag, Flags};
use crate::selector::Goal;

pub struct InertGoal {
    flags: Flags,
    name: &'static str,
}

impl InertGoal {
    pub fn new(name: &'static str, flags: &[Flag]) -> InertGoal {
        InertGoal {
            flags: Flags::of(flags),
            name,
        }
    }
}

impl<C: ?Sized> Goal<C> for InertGoal {
    fn debug_name(&self) -> &'static str {
        self.name
    }

    fn flags(&self) -> Flags {
        self.flags
    }

    fn can_use(&mut self, _mob: &mut C) -> bool {
        false
    }
}
