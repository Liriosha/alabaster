use calcite_nbt::{Compound, Tag};
use calcite_random::RandomSource;

use crate::game::entities::insecure_uuid;
use crate::messages::ConnectionId;
use crate::world::boss_event::{self, BossEvent, ServerBossEvent};

const RED: i32 = 2;
const NOTCHED_10: i32 = 2;
const NO_PROPERTIES: u8 = 0;
const RAID: &str = "event.minecraft.raid";
const REMAINING: &str = "event.minecraft.raid.raiders_remaining";
const VICTORY: &str = "event.minecraft.raid.victory.full";
const DEFEAT: &str = "event.minecraft.raid.defeat.full";
const SEPARATOR: &str = " - ";

pub use crate::world::boss_event::Outbox;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Viewer {
    pub connection: ConnectionId,
    pub entity: i32,
}

impl boss_event::Viewer for Viewer {
    fn connection(&self) -> ConnectionId {
        self.connection
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Title {
    Raid,
    Remaining(i32),
    Victory,
    Defeat,
}

impl Title {
    fn tag(self) -> Tag {
        match self {
            Title::Raid => translatable(RAID, Vec::new()),
            Title::Victory => translatable(VICTORY, Vec::new()),
            Title::Defeat => translatable(DEFEAT, Vec::new()),
            Title::Remaining(count) => {
                let Tag::Compound(mut raid) = translatable(RAID, Vec::new()) else {
                    unreachable!("a translatable title is a compound");
                };
                let remaining = translatable(REMAINING, vec![Tag::Int(count)]);
                raid.insert(
                    "extra".to_owned(),
                    Tag::List(vec![Tag::String(SEPARATOR.to_owned()), remaining]),
                );
                Tag::Compound(raid.into_java_order())
            }
        }
    }
}

fn translatable(key: &str, args: Vec<Tag>) -> Tag {
    let mut compound = Compound::new();
    compound.insert("translate".to_owned(), Tag::String(key.to_owned()));
    if !args.is_empty() {
        compound.insert("with".to_owned(), Tag::List(args));
    }
    Tag::Compound(compound.into_java_order())
}

pub struct RaidBar {
    event: ServerBossEvent<Viewer>,
    title: Title,
}

impl RaidBar {
    pub fn new(random: &mut impl RandomSource) -> RaidBar {
        let event = BossEvent::new(
            insecure_uuid(random),
            Title::Raid.tag(),
            RED,
            NOTCHED_10,
            NO_PROPERTIES,
        );
        RaidBar {
            event: ServerBossEvent::new(event),
            title: Title::Raid,
        }
    }

    pub fn viewers(&self) -> &[Viewer] {
        self.event.viewers()
    }

    pub fn set_progress(&mut self, progress: f32, out: &mut Outbox) {
        self.event.set_progress(progress, out);
    }

    pub fn set_title(&mut self, title: Title, out: &mut Outbox) {
        if title != self.title {
            self.title = title;
            self.event.set_name(title.tag(), out);
        }
    }

    pub fn set_visible(&mut self, visible: bool, out: &mut Outbox) {
        self.event.set_visible(visible, out);
    }

    pub fn add_player(&mut self, viewer: Viewer, out: &mut Outbox) {
        self.event.add_player(viewer, out);
    }

    pub fn remove_player(&mut self, viewer: Viewer, out: &mut Outbox) {
        self.event.remove_player(viewer, out);
    }

    pub fn remove_all_players(&mut self, out: &mut Outbox) {
        self.event.remove_all_players(out);
    }
}
