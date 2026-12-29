use crate::world::blocks::Pos;
use crate::world::portal_kind::PortalKind;

const DECAY: i32 = 4;

#[derive(Clone, Copy)]
pub struct PortalUse {
    pub kind: PortalKind,
    pub entry: Pos,
}

#[derive(Clone, Copy)]
pub struct PortalProcess {
    kind: PortalKind,
    entry: Pos,
    time: i32,
    inside_this_tick: bool,
}

pub fn set_inside(process: &mut Option<PortalProcess>, kind: PortalKind, pos: Pos) {
    match process {
        Some(process) if process.kind == kind => {
            if !process.inside_this_tick {
                process.entry = pos;
                process.inside_this_tick = true;
            }
        }
        process => {
            *process = Some(PortalProcess {
                kind,
                entry: pos,
                time: 0,
                inside_this_tick: true,
            })
        }
    }
}

pub fn inside_this_tick(process: &Option<PortalProcess>) -> bool {
    process.is_some_and(|process| process.inside_this_tick)
}

pub fn advance(
    slot: &mut Option<PortalProcess>,
    allowed: bool,
    transition_time: impl FnOnce(PortalKind) -> i32,
) -> Option<PortalUse> {
    let process = slot.as_mut()?;
    let ready = if process.inside_this_tick {
        process.inside_this_tick = false;
        let time = process.time;
        if allowed {
            process.time += 1;
        }
        allowed && time >= transition_time(process.kind)
    } else {
        process.time = (process.time - DECAY).max(0);
        false
    };
    if ready {
        return Some(PortalUse {
            kind: process.kind,
            entry: process.entry,
        });
    }
    if process.time <= 0 {
        *slot = None;
    }
    None
}
