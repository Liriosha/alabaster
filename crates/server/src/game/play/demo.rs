use crate::outbox::Outbox;
use calcite_protocol::play;

use super::PlayListener;
use crate::game::send;
use crate::game::text::Text;

const DEMO_EVENT: u8 = 5;
const INTRO_TICKS: i32 = 20;
const TOTAL_PLAY_TICKS: i64 = 120_500;
const DAY_TICKS: i64 = 24_000;
const DAY_MESSAGE_TIME: i64 = 500;
const LAST_DAY: i64 = 6;
const WARNING_DAY: i64 = 5;
const WARNING_TIME: i64 = 22_000;
const REMINDER_TICKS: i32 = 100;
const FIRST_DAY_HINTS: [(i64, f32); 3] = [(100, 101.0), (175, 102.0), (250, 103.0)];
const ENDED_EVENT: f32 = 104.0;

#[derive(Default)]
pub struct Demo {
    displayed_intro: bool,
    ended: bool,
    ended_reminder: i32,
    ticks: i32,
}

impl PlayListener {
    pub(in crate::game) fn tick_demo(&mut self, commands: &Outbox, time: i64) {
        let accepts = self.accepts_system_chat();
        let Some(demo) = &mut self.demo else {
            return;
        };
        demo.ticks += 1;
        let day = time / DAY_TICKS + 1;
        if !demo.displayed_intro && demo.ticks > INTRO_TICKS {
            demo.displayed_intro = true;
            send(commands, play::game_event(DEMO_EVENT, 0.0));
        }
        demo.ended = time > TOTAL_PLAY_TICKS;
        if demo.ended {
            demo.ended_reminder += 1;
        }
        let message =
            |key: &str| play::system_chat(&Text::translatable(key, Vec::new()).into_tag(), false);
        if time % DAY_TICKS == DAY_MESSAGE_TIME {
            if day == LAST_DAY {
                send(commands, play::game_event(DEMO_EVENT, ENDED_EVENT));
            } else if day < LAST_DAY && accepts {
                send(commands, message(&format!("demo.day.{day}")));
            }
        } else if day == 1 {
            if let Some((_, value)) = FIRST_DAY_HINTS.iter().find(|(at, _)| *at == time) {
                send(commands, play::game_event(DEMO_EVENT, *value));
            }
        } else if day == WARNING_DAY && time % DAY_TICKS == WARNING_TIME && accepts {
            send(commands, message("demo.day.warning"));
        }
    }

    pub(super) fn demo_refuses(&mut self, commands: &Outbox) -> bool {
        let accepts = self.accepts_system_chat();
        let Some(demo) = self.demo.as_mut().filter(|demo| demo.ended) else {
            return false;
        };
        if demo.ended_reminder > REMINDER_TICKS {
            if accepts {
                send(
                    commands,
                    play::system_chat(
                        &Text::translatable("demo.reminder", Vec::new()).into_tag(),
                        false,
                    ),
                );
            }
            demo.ended_reminder = 0;
        }
        true
    }
}
