use calcite_data::Block;
use calcite_nbt::Tag;
use calcite_worldgen::template::geometry::{Mirror, Rotation, offset, transform};

use super::super::Game;
use super::info::{InfoId, TestError};
use super::registry::TestKind;
use super::structure::{RUNNING, start_corner};
use crate::game::text::Text;
use crate::world::block_entities::{Data, type_name};
use crate::world::blocks::Pos;
use crate::world::interaction::value;

const ALWAYS_PASS: &str = "minecraft:always_pass";
const START: &str = "start";
const LOG: &str = "log";
const FAIL: &str = "fail";
const ACCEPT: &str = "accept";

fn mode_name(mode: &str) -> Tag {
    Text::translatable(&format!("test_block.mode.{mode}"), Vec::new()).into_tag()
}

impl Game {
    fn assertion(&self, id: InfoId, message: Tag) -> TestError {
        TestError::Assert {
            message,
            tick: self.game_tests.infos[id].tick,
        }
    }

    fn absolute_pos(&self, id: InfoId, relative: Pos) -> Pos {
        let origin = self
            .info_test_box(id)
            .map_or([0; 3], |test| start_corner(&test));
        let rotation = Rotation::ALL[self.game_tests.infos[id].rotation()];
        transform(offset(origin, relative), Mirror::None, rotation, origin)
    }

    fn test_chunks_loaded(&self, id: InfoId) -> bool {
        let Some(area) = self.info_test_box(id).map(|test| test.structure_box()) else {
            return true;
        };
        let level = self.game_tests.infos[id].level;
        (area.min[0] >> 4..=area.max[0] >> 4).all(|x| {
            (area.min[2] >> 4..=area.max[2] >> 4).all(|z| self.entity_ticking(level, (x, z)))
        })
    }

    pub(in crate::game) fn tick_test(&mut self, id: InfoId) {
        if self.game_tests.infos[id].done {
            return;
        }
        self.keep_test_instance(id);
        let info = &mut self.game_tests.infos[id];
        if info.error.is_some() {
            info.finish();
        } else {
            if !info.chunks_loaded && !self.test_chunks_loaded(id) {
                return;
            }
            self.game_tests.infos[id].chunks_loaded = true;
        }
        self.tick_test_internal(id);
        let info = &self.game_tests.infos[id];
        if info.done {
            if info.error.is_some() {
                self.test_failed(id);
            } else {
                self.test_passed(id);
            }
        }
    }

    fn tick_test_internal(&mut self, id: InfoId) {
        let info = &mut self.game_tests.infos[id];
        info.tick += 1;
        if info.tick < 0 {
            return;
        }
        if !info.started {
            self.start_test(id);
        }
        while let Some((next, end)) = self.game_tests.infos[id].each_tick
            && next <= self.game_tests.infos[id].tick
            && next < end
        {
            self.game_tests.infos[id].each_tick = Some((next + 1, end));
            if let Err(error) = self.block_based_tick(id) {
                self.game_tests.infos[id].error = Some(error);
            }
        }
        let info = &mut self.game_tests.infos[id];
        if info.tick > info.test.max_ticks {
            let message = Text::translatable(
                "test.error.timeout.no_result",
                vec![Tag::Int(info.test.max_ticks)],
            );
            info.error = Some(TestError::Timeout(message.into_tag()));
        }
    }

    fn start_test(&mut self, id: InfoId) {
        let info = &mut self.game_tests.infos[id];
        info.started = true;
        info.start_timer();
        self.change_info_test(id, |test| {
            test.data.status = RUNNING;
            test.data.error_message = None;
        });
        let result = match self.game_tests.infos[id].test.kind.clone() {
            TestKind::Function(function) if function == ALWAYS_PASS => {
                self.succeed_test(id);
                Ok(())
            }
            TestKind::Function(function) => Err(TestError::Unknown(format!(
                "Trying to access missing test function: {function}"
            ))),
            TestKind::BlockBased => self.block_based_run(id),
        };
        if let Err(error) = result {
            self.game_tests.infos[id].error = Some(error);
        }
    }

    fn succeed_test(&mut self, id: InfoId) {
        if self.game_tests.infos[id].error.is_some() {
            return;
        }
        self.game_tests.infos[id].finish();
        let Some(test) = self.info_test_box(id) else {
            return;
        };
        let level = self.game_tests.infos[id].level;
        for entity in self.entities[level].search(&test.structure_box().aabb().inflate([1.0; 3])) {
            self.discard_entity(level, entity);
        }
    }

    fn find_test_blocks(&self, id: InfoId, mode: &str) -> Vec<Pos> {
        let Some(test) = self.info_test_box(id) else {
            return Vec::new();
        };
        let area = test.structure_box();
        let spans = std::array::from_fn::<i32, 3, _>(|axis| area.max[axis] - area.min[axis] + 1);
        let [x_size, y_size, z_size] = if self.game_tests.infos[id].rotation() % 2 == 1 {
            [spans[2], spans[1], spans[0]]
        } else {
            spans
        };
        let level = &self.shared.world.levels[self.game_tests.infos[id].level];
        let test_block = Block::from_name("minecraft:test_block");
        let mut found = Vec::new();
        for z in 0..z_size {
            for y in 0..y_size {
                for x in 0..x_size {
                    let state = level.block(self.absolute_pos(id, [x, y, z]));
                    if Some(state.block()) == test_block && value(state, "mode") == Some(mode) {
                        found.push([x, y, z]);
                    }
                }
            }
        }
        found
    }

    fn test_block_entity(
        &self,
        id: InfoId,
        relative: Pos,
    ) -> Result<(Pos, bool, String), TestError> {
        let absolute = self.absolute_pos(id, relative);
        let tick = self.game_tests.infos[id].tick;
        let failure = |message: Text| TestError::AssertPos {
            message: message.into_tag(),
            absolute,
            relative,
            tick,
        };
        match self.shared.world.levels[self.game_tests.infos[id].level].block_entity(absolute) {
            None => Err(failure(Text::translatable(
                "test.error.missing_block_entity",
                Vec::new(),
            ))),
            Some(entity) => match &entity.data {
                Data::TestBlock(test) => Ok((absolute, test.triggered, test.message.clone())),
                _ => Err(failure(Text::translatable(
                    "test.error.wrong_block_entity",
                    vec![Tag::String(type_name(entity.kind).to_owned())],
                ))),
            },
        }
    }

    fn block_based_run(&mut self, id: InfoId) -> Result<(), TestError> {
        let starts = self.find_test_blocks(id, START);
        if starts.is_empty() {
            return Err(self.assertion(
                id,
                Text::translatable("test_block.error.missing", vec![mode_name(START)]).into_tag(),
            ));
        }
        if starts.len() != 1 {
            return Err(self.assertion(
                id,
                Text::translatable("test_block.error.too_many", vec![mode_name(START)]).into_tag(),
            ));
        }
        let (start, _, _) = self.test_block_entity(id, starts[0])?;
        let level = self.game_tests.infos[id].level;
        self.shared.world.levels[level].trigger_test_block(start);
        let info = &mut self.game_tests.infos[id];
        info.each_tick = Some((info.tick, info.test.max_ticks));
        Ok(())
    }

    fn block_based_tick(&mut self, id: InfoId) -> Result<(), TestError> {
        let accepts = self.find_test_blocks(id, ACCEPT);
        if accepts.is_empty() {
            return Err(self.assertion(
                id,
                Text::translatable("test_block.error.missing", vec![mode_name(ACCEPT)]).into_tag(),
            ));
        }
        for &pos in &accepts {
            if self.test_block_entity(id, pos)?.1 {
                self.succeed_test(id);
                return Ok(());
            }
        }
        for pos in self.find_test_blocks(id, FAIL) {
            let (_, triggered, message) = self.test_block_entity(id, pos)?;
            if triggered {
                return Err(self.assertion(id, Tag::String(message)));
            }
        }
        let level = self.game_tests.infos[id].level;
        for pos in self.find_test_blocks(id, LOG) {
            let (absolute, triggered, _) = self.test_block_entity(id, pos)?;
            if triggered {
                let world_level = &mut self.shared.world.levels[level];
                world_level.trigger_test_block(absolute);
                world_level.reset_test_block(absolute);
            }
        }
        Ok(())
    }
}
