#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    Move,
    Look,
    Jump,
    Target,
}

impl Flag {
    pub const ALL: [Flag; 4] = [Flag::Move, Flag::Look, Flag::Jump, Flag::Target];

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags(u8);

impl Flags {
    pub const NONE: Flags = Flags(0);

    pub fn of(flags: &[Flag]) -> Flags {
        Flags(flags.iter().fold(0, |bits, flag| bits | flag.bit()))
    }

    pub fn contains(self, flag: Flag) -> bool {
        self.0 & flag.bit() != 0
    }

    pub fn intersects(self, other: Flags) -> bool {
        self.0 & other.0 != 0
    }

    pub fn with(self, flag: Flag, on: bool) -> Flags {
        if on {
            Flags(self.0 | flag.bit())
        } else {
            Flags(self.0 & !flag.bit())
        }
    }

    pub fn iter(self) -> impl Iterator<Item = Flag> {
        Flag::ALL
            .into_iter()
            .filter(move |flag| self.contains(*flag))
    }
}
