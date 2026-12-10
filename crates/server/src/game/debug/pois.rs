use crate::outbox::Outbox;
use calcite_protocol::play;

use super::chunk_values::{Subscribers, Tracker};
use crate::game::spawning::is_village;
use crate::messages::Command;
use crate::world::{Level, PoiEvent};

const SECTION_CENTER: i32 = 8;

pub(super) struct PoiValues {
    pub(super) pois: Subscribers,
    pub(super) sections: Subscribers,
}

fn chunk_of(pos: [i32; 3]) -> (i32, i32) {
    (pos[0] >> 4, pos[2] >> 4)
}

fn poi_value(level: &Level, pos: [i32; 3]) -> Option<Vec<u8>> {
    let record = level.poi.borrow_mut().record_at(pos)?;
    Some(play::debug_poi(
        pos,
        i32::from(record.kind),
        record.free_tickets,
    ))
}

fn village_sections(level: &Level, pos: [i32; 3]) -> Vec<([i32; 3], Option<Vec<u8>>)> {
    let [x, y, z] = pos.map(|axis| axis >> 4);
    let mut sections = Vec::with_capacity(27);
    for dz in -1..=1 {
        for dx in -1..=1 {
            for dy in -1..=1 {
                let center =
                    [x + dx, y + dy, z + dz].map(|section| (section << 4) + SECTION_CENTER);
                sections.push((center, is_village(level, center).then(Vec::new)));
            }
        }
    }
    sections
}

impl PoiValues {
    pub(super) fn new(pois: i32, sections: i32) -> PoiValues {
        PoiValues {
            pois: Subscribers::new(pois),
            sections: Subscribers::new(sections),
        }
    }

    pub(super) fn watched(&self) -> bool {
        self.pois.has_any() || self.sections.has_any()
    }

    pub(super) fn keep_present(&mut self, present: &[u128]) {
        self.pois.keep_present(present);
        self.sections.keep_present(present);
    }

    pub(super) fn send_initial(
        &self,
        level: &Level,
        uuid: u128,
        chunk: (i32, i32),
        commands: &Outbox,
    ) {
        self.send_chunk(
            level,
            chunk,
            commands,
            self.pois.is_subscribed(uuid),
            self.sections.is_subscribed(uuid),
        );
    }

    pub(super) fn send_chunk(
        &self,
        level: &Level,
        chunk: (i32, i32),
        commands: &Outbox,
        pois: bool,
        sections: bool,
    ) {
        if !pois && !sections {
            return;
        }
        let records = level.poi.borrow_mut().in_chunk(chunk.0, chunk.1);
        for record in records {
            if pois {
                let value =
                    play::debug_poi(record.pos, i32::from(record.kind), record.free_tickets);
                let _ = commands.send(Command::Send(play::debug_block_value(
                    record.pos,
                    self.pois.subscription(),
                    Some(&value),
                )));
            }
            if sections {
                for (center, value) in village_sections(level, record.pos) {
                    let _ = commands.send(Command::Send(play::debug_block_value(
                        center,
                        self.sections.subscription(),
                        value.as_deref(),
                    )));
                }
            }
        }
    }

    pub(super) fn send_events(&self, level: &Level, events: &[PoiEvent], trackers: &[Tracker<'_>]) {
        for &event in events {
            let (pos, changes_sections) = match event {
                PoiEvent::Added(pos) | PoiEvent::Removed(pos) => (pos, true),
                PoiEvent::Updated(pos) => (pos, false),
            };
            let value = if matches!(event, PoiEvent::Removed(_)) {
                None
            } else {
                poi_value(level, pos)
            };
            self.pois.send_to_tracking(
                chunk_of(pos),
                &play::debug_block_value(pos, self.pois.subscription(), value.as_deref()),
                trackers,
            );
            if changes_sections && self.sections.has_any() {
                for (center, value) in village_sections(level, pos) {
                    let packet = play::debug_block_value(
                        center,
                        self.sections.subscription(),
                        value.as_deref(),
                    );
                    self.sections
                        .send_to_tracking(chunk_of(center), &packet, trackers);
                }
            }
        }
    }
}
