use std::cell::{Cell, RefCell};
use std::rc::Rc;

use calcite_data::Direction;
use calcite_nbt::Tag;
use calcite_protocol::plain_text;
use jiff::fmt::strtime;

use super::Game;
use super::commands::execution::{Callback, Sink};
use super::commands::{CommandSource, Source, Target};
use super::component::{self, Component};
use super::entities::minecart::{self, CartCommand};
use super::text::Text;
use crate::world::{CommandOutcome, CommandRequest};

const DEFAULT_NAME: &str = "@";

#[derive(Default)]
pub struct CommandOutput(RefCell<Option<Option<Tag>>>);

impl CommandOutput {
    fn open(&self) {
        self.0.replace(Some(None));
    }

    fn close(&self) -> Option<Tag> {
        self.0.take().flatten()
    }

    pub fn record(&self, message: &Tag) {
        if let Some(last) = self.0.borrow_mut().as_mut() {
            let time =
                strtime::format("%H:%M:%S", &calcite_java::time_zone::now()).unwrap_or_default();
            *last = Some(
                Text::literal(&format!("[{time}] "))
                    .append(message.clone())
                    .into_tag(),
            );
        }
    }
}

pub fn command_block_name(custom: Option<&Component>) -> (String, Tag) {
    let display = custom.map_or_else(|| Tag::String(DEFAULT_NAME.to_owned()), component::encode);
    (plain_text(&display), display)
}

pub fn y_rot(direction: Direction) -> f32 {
    match direction {
        Direction::South => 0.0,
        Direction::West => 90.0,
        Direction::North => 180.0,
        Direction::East | Direction::Up | Direction::Down => 270.0,
    }
}

impl Game {
    pub(super) fn run_block_command(
        &mut self,
        level: usize,
        request: CommandRequest,
    ) -> CommandOutcome {
        self.send_level_events(level);
        let center = request.pos.map(|axis| f64::from(axis) + 0.5);
        let name = command_block_name(request.name.as_ref());
        let source = CommandSource::command_block(
            level,
            center,
            y_rot(request.facing),
            name,
            request.track_output,
        );
        let (successes, output) = self.perform_counted(&source, &request.command);
        self.update_command_rules(level);
        CommandOutcome { successes, output }
    }

    pub(in crate::game) fn run_cart_command(&mut self, level: usize, id: i32, cart: CartCommand) {
        let target = Target::Entity(level, id);
        let Some(view) = self.view(target) else {
            return;
        };
        let [y_rot, x_rot] = cart.rotation;
        let source = CommandSource::command_block(
            level,
            cart.position,
            y_rot,
            (String::new(), Tag::String(String::new())),
            cart.track_output,
        );
        let source = source
            .with_rotation([y_rot, x_rot])
            .with_entity(target, view, &self.shared);
        let (successes, output) = self.perform_counted(&source, &cart.command);
        let game_time = self.shared.world.data.game_time;
        if let Some(entity) = self.entities[level].get_mut(id) {
            minecart::finish_command(entity, successes, output, game_time);
        }
    }

    fn perform_counted(&mut self, source: &CommandSource, command: &str) -> (i32, Option<Tag>) {
        let successes = Rc::new(Cell::new(0));
        let source: Source =
            source.with_callback(Callback::of(Sink::CountSuccesses(Rc::clone(&successes))));
        self.command_output.open();
        self.perform_prefixed_command(source, command);
        (successes.get(), self.command_output.close())
    }
}
