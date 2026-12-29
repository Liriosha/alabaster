use crate::generated::{INSTRUMENTS, NOTE_PITCHES, REDSTONE_BLOCKS, REDSTONE_STATES};
use crate::{Block, BlockState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedstoneRule {
    Inert,
    Wire,
    Torch,
    WallTorch,
    Repeater,
    Comparator,
    Button,
    Plate,
    Lever,
    Observer,
    Target,
    Lamp,
    Door,
    TrapDoor,
    FenceGate,
    Note,
    Dispenser,
    Piston,
    PistonHead,
    MovingPiston,
    Hopper,
    Lectern,
    Crafter,
    Container,
    Jukebox,
    CopperBulb,
    Rail,
    PoweredRail,
    DetectorRail,
    Bell,
    Sponge,
    WetSponge,
    Skull,
    Tripwire,
    TripwireHook,
    LightningRod,
    SculkSensor,
    Tnt,
    Shelf,
    TestBlock,
    CommandBlock,
    StructureBlock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushReaction {
    PushPull,
    Push,
    Popped,
    Immoveable,
    IgnoreEntity,
}

pub(crate) struct RedstoneBlock {
    pub(crate) rule: RedstoneRule,
    pub(crate) pressed_ticks: i32,
    pub(crate) click_on: i32,
    pub(crate) click_off: i32,
    pub(crate) arrows: bool,
    pub(crate) instrument: usize,
    pub(crate) push: PushReaction,
}

pub(crate) struct RedstoneState {
    pub(crate) signal_source: bool,
    pub(crate) analog: i8,
}

pub struct Instrument {
    pub name: &'static str,
    pub tunable: bool,
    pub custom_sound: bool,
    pub works_above_note_block: bool,
    pub sound: i32,
}

pub struct ButtonClicks {
    pub pressed_ticks: i32,
    pub on: u32,
    pub off: u32,
    pub arrows: bool,
}

impl Block {
    pub fn redstone_rule(self) -> RedstoneRule {
        self.redstone().rule
    }

    pub fn button_clicks(self) -> Option<ButtonClicks> {
        let redstone = self.redstone();
        Some(ButtonClicks {
            pressed_ticks: redstone.pressed_ticks,
            on: u32::try_from(redstone.click_on).ok()?,
            off: u32::try_from(redstone.click_off).ok()?,
            arrows: redstone.arrows,
        })
    }

    pub fn push_reaction(self) -> PushReaction {
        self.redstone().push
    }

    pub fn instrument(self) -> &'static Instrument {
        &INSTRUMENTS[self.redstone().instrument]
    }

    fn redstone(self) -> &'static RedstoneBlock {
        &REDSTONE_BLOCKS[usize::from(self.id())]
    }
}

impl BlockState {
    pub fn is_signal_source(self) -> bool {
        self.redstone().signal_source
    }

    pub fn analog_output(self) -> Option<i32> {
        let analog = self.redstone().analog;
        (analog >= 0).then_some(i32::from(analog))
    }

    fn redstone(self) -> &'static RedstoneState {
        &REDSTONE_STATES[usize::from(self.id())]
    }
}

pub fn note_pitch(note: usize) -> Option<f32> {
    NOTE_PITCHES.get(note).copied()
}

pub fn instrument_named(name: &str) -> Option<&'static Instrument> {
    INSTRUMENTS
        .iter()
        .find(|instrument| instrument.name == name)
}
