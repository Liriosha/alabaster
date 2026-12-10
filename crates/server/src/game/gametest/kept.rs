use calcite_data::Block;

use super::super::Game;
use super::bounds::TestBox;
use super::info::InfoId;
use crate::world::block_entities::{Data, TestInstance};

fn live_test(game: &Game, id: InfoId) -> Option<(u64, &TestInstance)> {
    let info = &game.game_tests.infos[id];
    let entity = game.shared.world.levels[info.level].block_entity(info.block?)?;
    match &entity.data {
        Data::TestInstance(test) => Some((entity.serial, test)),
        _ => None,
    }
}

impl Game {
    pub(in crate::game) fn keep_test_instance(&mut self, id: InfoId) {
        let Some((serial, test)) = live_test(self, id) else {
            return;
        };
        if self.game_tests.infos[id]
            .kept
            .as_ref()
            .is_some_and(|(kept, _)| *kept != serial)
        {
            return;
        }
        let kept = Some((serial, test.clone()));
        self.game_tests.infos[id].kept = kept;
    }

    fn kept_detached(&self, id: InfoId) -> bool {
        let Some((kept, _)) = &self.game_tests.infos[id].kept else {
            return false;
        };
        live_test(self, id).is_none_or(|(serial, _)| serial != *kept)
    }

    pub(in crate::game) fn info_test_instance(&self, id: InfoId) -> Option<&TestInstance> {
        if self.kept_detached(id) {
            return self.game_tests.infos[id]
                .kept
                .as_ref()
                .map(|(_, test)| test);
        }
        live_test(self, id).map(|(_, test)| test)
    }

    pub(in crate::game) fn info_test_box(&self, id: InfoId) -> Option<TestBox> {
        let pos = self.game_tests.infos[id].block?;
        self.info_test_instance(id)
            .map(|test| TestBox::of(pos, test))
    }

    pub(in crate::game) fn change_info_test(
        &mut self,
        id: InfoId,
        change: impl FnOnce(&mut TestInstance),
    ) {
        let info = &self.game_tests.infos[id];
        let (level, Some(pos)) = (info.level, info.block) else {
            return;
        };
        if !self.kept_detached(id) {
            self.change_test_data(level, pos, change);
            self.keep_test_instance(id);
            return;
        }
        if let Some((_, test)) = &mut self.game_tests.infos[id].kept {
            change(test);
        }
        let instance =
            Block::from_name("minecraft:test_instance_block").expect("the test instance block");
        let world_level = &mut self.shared.world.levels[level];
        world_level.mark_block_entity_unsaved(pos);
        world_level.update_neighbour_for_output_signal(pos, instance);
        world_level.send_block_updated(pos);
    }
}
