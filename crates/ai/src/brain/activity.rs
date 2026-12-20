use calcite_java::string_hash;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Activity {
    Core,
    Idle,
    Work,
    Play,
    Rest,
    Meet,
    Panic,
    Raid,
    PreRaid,
    Hide,
    Fight,
    Celebrate,
    AdmireItem,
    Avoid,
    Ride,
    PlayDead,
    LongJump,
    Ram,
    Tongue,
    Swim,
    LaySpawn,
    Sniff,
    Investigate,
    Roar,
    Emerge,
    Dig,
}

const NAMES: [&str; 26] = [
    "core",
    "idle",
    "work",
    "play",
    "rest",
    "meet",
    "panic",
    "raid",
    "pre_raid",
    "hide",
    "fight",
    "celebrate",
    "admire_item",
    "avoid",
    "ride",
    "play_dead",
    "long_jump",
    "ram",
    "tongue",
    "swim",
    "lay_spawn",
    "sniff",
    "investigate",
    "roar",
    "emerge",
    "dig",
];

impl Activity {
    pub const ALL: [Activity; 26] = [
        Activity::Core,
        Activity::Idle,
        Activity::Work,
        Activity::Play,
        Activity::Rest,
        Activity::Meet,
        Activity::Panic,
        Activity::Raid,
        Activity::PreRaid,
        Activity::Hide,
        Activity::Fight,
        Activity::Celebrate,
        Activity::AdmireItem,
        Activity::Avoid,
        Activity::Ride,
        Activity::PlayDead,
        Activity::LongJump,
        Activity::Ram,
        Activity::Tongue,
        Activity::Swim,
        Activity::LaySpawn,
        Activity::Sniff,
        Activity::Investigate,
        Activity::Roar,
        Activity::Emerge,
        Activity::Dig,
    ];

    pub fn name(self) -> &'static str {
        NAMES[self as usize]
    }

    pub fn named(name: &str) -> Option<Activity> {
        let path = name.strip_prefix("minecraft:").unwrap_or(name);
        NAMES
            .iter()
            .position(|candidate| *candidate == path)
            .map(|index| Activity::ALL[index])
    }

    pub fn java_hash(self) -> i32 {
        string_hash(self.name())
    }
}
