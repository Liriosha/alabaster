use calcite_codec::{
    DataResult, Fields, field, fixed_ints, int, list, long, map, optional_field, string,
};
use calcite_nbt::{Compound, Tag};
use calcite_world::{Parsed, identifier_key};

use super::rules::{RULES, TICKET_TYPES, TicketKind};
use super::tickets::Ticket;
use super::{ChunkMap, ChunkPos};

pub const TICKETS_FILE: &str = "chunk_tickets";
const TICKETS: &str = "tickets";
const CHUNK_POS: &str = "chunk_pos";
const TYPE: &str = "type";
const LEVEL: &str = "level";
const TICKS_LEFT: &str = "ticks_left";

pub type SavedTickets = Vec<(ChunkPos, Ticket)>;

impl ChunkMap {
    pub fn mark_tickets_dirty(&mut self) {
        self.tickets.dirty = true;
    }

    pub fn saved_tickets(&mut self) -> Option<Compound> {
        if !self.tickets.dirty {
            return None;
        }
        self.tickets.dirty = false;
        let tickets: Vec<Tag> = self
            .tickets
            .persisted()
            .into_iter()
            .map(|((x, z), ticket)| {
                let mut saved = Compound::new();
                saved.insert(CHUNK_POS.to_owned(), Tag::IntArray(vec![x, z]));
                saved.insert(
                    TYPE.to_owned(),
                    Tag::String(RULES.ticket_name(ticket.kind).to_owned()),
                );
                saved.insert(LEVEL.to_owned(), Tag::Int(i32::from(ticket.level)));
                if ticket.ticks_left != 0 {
                    saved.insert(TICKS_LEFT.to_owned(), Tag::Long(ticket.ticks_left));
                }
                Tag::Compound(saved)
            })
            .collect();
        let mut data = Compound::new();
        if !tickets.is_empty() {
            data.insert(TICKETS.to_owned(), Tag::List(tickets));
        }
        Some(data)
    }

    pub fn restore_tickets(&mut self, tickets: SavedTickets) {
        for (pos, ticket) in tickets {
            self.add_now(pos, ticket);
        }
    }
}

pub fn load_tickets(saved: Option<&Compound>) -> Parsed<Option<SavedTickets>> {
    let Some(saved) = saved else {
        return Parsed {
            value: None,
            problem: None,
        };
    };
    let decoded = optional_field(saved, TICKETS, |tickets| list(tickets, saved_ticket));
    Parsed::of(
        decoded.map(|tickets| Some(tickets.unwrap_or_default())),
        || Some(Vec::new()),
    )
}

fn saved_ticket(tag: &Tag) -> DataResult<'_, (ChunkPos, Ticket)> {
    map(tag).flat_map(|saved| {
        let mut fields = Fields::new();
        let pos = fields.take(field(saved, CHUNK_POS, fixed_ints::<2>));
        let kind = fields.take(field(saved, TYPE, ticket_kind));
        let level = fields.take(field(saved, LEVEL, non_negative_int));
        let ticks_left = fields.take(optional_field(saved, TICKS_LEFT, long));
        fields.finish(|| {
            let [x, z] = pos?;
            let level = u8::try_from(level?).unwrap_or(u8::MAX);
            Some((
                (x, z),
                Ticket {
                    kind: kind?,
                    level,
                    ticks_left: ticks_left?.unwrap_or(0),
                },
            ))
        })
    })
}

fn ticket_kind(tag: &Tag) -> DataResult<'_, TicketKind> {
    string(tag).flat_map(|name| match identifier_key(&name) {
        Ok(id) => match RULES.ticket_named(&id) {
            Some(kind) => DataResult::Success(kind),
            None => {
                DataResult::error(move || format!("Unknown registry key in {TICKET_TYPES}: {id}"))
            }
        },
        Err(error) => DataResult::error(move || error),
    })
}

fn non_negative_int(tag: &Tag) -> DataResult<'_, i32> {
    int(tag).flat_map(|value| {
        if value >= 0 {
            DataResult::Success(value)
        } else {
            DataResult::error(move || format!("Value must be non-negative: {value}"))
        }
    })
}
