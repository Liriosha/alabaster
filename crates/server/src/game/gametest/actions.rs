use std::rc::Rc;

use calcite_data::Block;
use calcite_nbt::Tag;

use super::super::Game;
use super::super::commands::{CommandSource, Source};
use super::info::{GameTestInfo, RetryOptions};
use super::registry::{ROTATIONS, test_instance};
use super::runner::{MAX_TESTS_PER_BATCH, Runner, Spawner, Summary, batch_infos};
use super::space::{test_box_at, test_instance_at};
use super::structure::CLEARED;
use crate::game::text::Text;
use crate::messages::ConnectionId;
use crate::world::blocks::Pos;
use crate::world::templates::TemplateCapture;

#[derive(Clone)]
pub enum Feedback {
    Source(Source),
    Player(ConnectionId),
}

fn test_name(id: Option<&str>) -> Tag {
    match id {
        Some(id) => Tag::String(id.to_owned()),
        None => Text::translatable("test_instance_block.invalid_test", Vec::new()).into_tag(),
    }
}

fn red_at(key: &str, [x, y, z]: Pos) -> Tag {
    Text::translatable(key, vec![Tag::Int(x), Tag::Int(y), Tag::Int(z)])
        .color("red")
        .into_tag()
}

impl Game {
    fn feedback(&self, feedback: &Feedback, message: &Tag) {
        match feedback {
            Feedback::Source(source) => self.send_source_message(source, message),
            Feedback::Player(id) => self.tell_player(*id, message),
        }
    }

    pub(in crate::game) fn track_and_start_runner(
        &mut self,
        source: &Source,
        mut runner: Runner,
    ) -> i32 {
        runner.batch_source = Some(source.clone());
        runner.summary = Some(Summary {
            source: source.clone(),
            tests: runner.all.clone(),
            dimensions: Vec::new(),
        });
        self.install_runner(runner);
        self.start_runner();
        1
    }

    pub(in crate::game) fn reset_test(&mut self, level: usize, pos: Pos, source: &Source) {
        self.reset_test_with(level, pos, &Feedback::Source(source.clone()));
    }

    pub(in crate::game) fn reset_test_with(&mut self, level: usize, pos: Pos, feedback: &Feedback) {
        if let Some(test) = test_box_at(&self.shared.world.levels[level], pos) {
            self.remove_barriers(level, &test);
        }
        self.clear_test_errors(level, pos);
        if self.place_test_structure(level, pos) {
            let id = test_instance_at(&self.shared.world.levels[level], pos)
                .and_then(|test| test.data.test.clone());
            let message = Text::translatable(
                "test_instance_block.reset_success",
                vec![test_name(id.as_deref())],
            )
            .color("green");
            self.feedback(feedback, &message.into_tag());
        }
        self.set_test_status(level, pos, CLEARED);
    }

    pub(in crate::game) fn run_test_block(&mut self, level: usize, pos: Pos, feedback: &Feedback) {
        let Some(instance) = test_instance_at(&self.shared.world.levels[level], pos).cloned()
        else {
            return;
        };
        let Some(test) = instance.data.test.as_deref().and_then(test_instance) else {
            self.feedback(feedback, &red_at("test_instance_block.error.no_test", pos));
            return;
        };
        if !self.place_test_structure(level, pos) {
            self.feedback(
                feedback,
                &red_at("test_instance_block.error.no_test_structure", pos),
            );
            return;
        }
        self.clear_test_errors(level, pos);
        self.clear_game_tests();
        self.game_tests.forget_failed();
        let starting = Text::translatable(
            "test_instance_block.starting",
            vec![Tag::String(test.id.clone())],
        );
        self.feedback(feedback, &starting.into_tag());
        let rotation = ROTATIONS
            .iter()
            .position(|name| *name == instance.data.rotation)
            .unwrap_or(0);
        let mut info = GameTestInfo::new(test, rotation, level, RetryOptions::NO_RETRIES);
        info.block = Some(pos);
        let id = self.game_tests.add(info);
        let batches = batch_infos(&mut self.game_tests, &[id], MAX_TESTS_PER_BATCH);
        let runner = Runner::new(batches, Spawner::InPlace, Spawner::NotSet, None);
        let source = Rc::new(CommandSource::console(&self.shared.world));
        self.track_and_start_runner(&source, runner);
    }

    pub(in crate::game) fn save_test_block(
        &mut self,
        level: usize,
        pos: Pos,
        feedback: &Feedback,
    ) -> Option<String> {
        let instance = test_instance_at(&self.shared.world.levels[level], pos)?.clone();
        let registered = instance.data.test.as_deref().and_then(test_instance);
        let Some(structure) = registered
            .map(|test| test.structure)
            .or_else(|| instance.data.test.clone())
        else {
            self.feedback(
                feedback,
                &red_at("test_instance_block.error.unable_to_save", pos),
            );
            return None;
        };
        let test = test_box_at(&self.shared.world.levels[level], pos)?;
        let ignored = [
            Block::from_name("minecraft:air")?,
            crate::world::structure_block::structure_void(),
        ];
        let capture = TemplateCapture {
            id: &structure,
            position: test.structure_pos(),
            size: instance.data.size,
            author: "",
            ignored: &ignored,
        };
        self.fill_template(level, &capture, !instance.data.ignore_entities);
        self.shared.world.templates.lock().save(&structure);
        Some(structure)
    }

    pub(in crate::game) fn export_test_block(
        &mut self,
        level: usize,
        pos: Pos,
        feedback: &Feedback,
    ) {
        if self.save_test_block(level, pos, feedback).is_some() {
            self.feedback(
                feedback,
                &Text::literal("Test structure exporting is disabled")
                    .color("red")
                    .into_tag(),
            );
        }
    }
}
