use calcite_nbt::Tag;
use calcite_protocol::play::{self, TestInstanceAction};

use super::component::{self, Decoding};
use super::gametest::{Feedback, TestInstanceDef, TestKind, test_instance, test_instance_at};
use super::text::Text;
use super::{Game, send};
use crate::messages::ConnectionId;

const INIT: i32 = 0;
const QUERY: i32 = 1;
const RESET: i32 = 3;
const SAVE: i32 = 4;
const EXPORT: i32 = 5;
const RUN: i32 = 6;
const ROTATIONS: [&str; 4] = ["none", "clockwise_90", "180", "counterclockwise_90"];
const STATUSES: [&str; 3] = ["cleared", "running", "finished"];

fn row(key: &str, value: Text) -> Text {
    Text::translatable(key, vec![value.color("blue").into_tag()])
        .append(Tag::String("\n".to_owned()))
}

fn describe(test: &TestInstanceDef) -> Tag {
    let (kind, function) = match &test.kind {
        TestKind::BlockBased => ("test_instance.type.block_based", None),
        TestKind::Function(function) => ("test_instance.type.function", Some(function)),
    };
    let mut described = row(
        "test_instance.description.type",
        Text::translatable(kind, Vec::new()),
    );
    if let Some(function) = function {
        described = described.append(
            row(
                "test_instance.description.function",
                Text::literal(function),
            )
            .into_tag(),
        );
    }
    let info = row(
        "test_instance.description.structure",
        Text::literal(&test.structure),
    )
    .append(
        row(
            "test_instance.description.batch",
            Text::literal(test.environment.registered_name()),
        )
        .into_tag(),
    )
    .append(
        row(
            "test_instance.description.dimension",
            Text::literal(&test.dimension),
        )
        .into_tag(),
    );
    described.append(info.into_tag()).into_tag()
}

fn normalized(message: &Tag) -> Tag {
    component::decode(&Decoding::new(), message)
        .into_result()
        .map_or_else(|_| message.clone(), |decoded| component::encode(&decoded))
}

impl Game {
    pub(super) fn handle_test_instance_action(
        &mut self,
        origin: ConnectionId,
        action: &TestInstanceAction,
    ) {
        let Some((allowed, level)) = self.with_player(origin, |player, _, shared| {
            (
                player.can_use_game_master_blocks(shared),
                player.level_index(),
            )
        }) else {
            return;
        };
        let pos = action.pos;
        if !allowed || test_instance_at(&self.shared.world.levels[level], pos).is_none() {
            return;
        }
        if action.action == QUERY || action.action == INIT {
            self.send_test_instance_status(origin, action);
            return;
        }
        self.change_test_data(level, pos, |test| {
            test.data.test = action.test.clone();
            test.data.size = action.size;
            test.data.rotation = ROTATIONS[action.rotation as usize];
            test.data.ignore_entities = action.ignore_entities;
            test.data.status = STATUSES[action.status as usize];
            test.data.error_message = action.error_message.as_ref().map(normalized);
        });
        let feedback = Feedback::Player(origin);
        match action.action {
            RESET => self.reset_test_with(level, pos, &feedback),
            SAVE => {
                self.save_test_block(level, pos, &feedback);
            }
            EXPORT => self.export_test_block(level, pos, &feedback),
            RUN => self.run_test_block(level, pos, &feedback),
            _ => {}
        }
        self.shared.world.levels[level].send_block_updated(pos);
        self.send_level_events(level);
    }

    fn send_test_instance_status(&mut self, origin: ConnectionId, action: &TestInstanceAction) {
        let test = action.test.as_deref().and_then(test_instance);
        let status = match &test {
            Some(test) => describe(test),
            None => Text::translatable("test_instance.description.no_test", Vec::new())
                .color("red")
                .into_tag(),
        };
        let size = match (action.action, &test) {
            (QUERY, Some(test)) => self
                .shared
                .world
                .templates
                .lock()
                .get(&test.structure)
                .map(|template| template.size),
            _ => None,
        };
        send(
            &self.peers[&origin].commands,
            play::test_instance_block_status(&status, size),
        );
    }
}
