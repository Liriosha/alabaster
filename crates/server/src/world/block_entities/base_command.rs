use calcite_nbt::{Compound, Tag};

use super::{bool_or, custom_name, int_or};
use crate::game::component::{self, Component};

const COMMAND: &str = "Command";
const SUCCESS_COUNT: &str = "SuccessCount";
const CUSTOM_NAME: &str = "CustomName";
const TRACK_OUTPUT: &str = "TrackOutput";
const LAST_OUTPUT: &str = "LastOutput";
const UPDATE_LAST_EXECUTION: &str = "UpdateLastExecution";
const LAST_EXECUTION: &str = "LastExecution";
const SEARGE: &str = "Searge";
const SEARGE_OUTPUT: &str = "#itzlipofutzli";
const NEVER: i64 = -1;

#[derive(Clone, Debug, PartialEq)]
pub struct BaseCommandBlock {
    pub command: String,
    pub success_count: i32,
    pub custom_name: Option<Box<Component>>,
    pub track_output: bool,
    pub last_output: Option<Tag>,
    pub update_last_execution: bool,
    pub last_execution: i64,
}

pub enum Perform {
    Finished(bool),
    Run,
}

impl Default for BaseCommandBlock {
    fn default() -> BaseCommandBlock {
        BaseCommandBlock {
            command: String::new(),
            success_count: 0,
            custom_name: None,
            track_output: true,
            last_output: None,
            update_last_execution: true,
            last_execution: NEVER,
        }
    }
}

impl BaseCommandBlock {
    pub fn load(tag: &Compound) -> BaseCommandBlock {
        let track_output = bool_or(tag, TRACK_OUTPUT, true);
        let update_last_execution = bool_or(tag, UPDATE_LAST_EXECUTION, true);
        let last_execution = match tag.get(LAST_EXECUTION).and_then(Tag::long_value) {
            Some(time) if update_last_execution => time,
            _ => NEVER,
        };
        BaseCommandBlock {
            command: match tag.get(COMMAND) {
                Some(Tag::String(command)) => command.clone(),
                _ => String::new(),
            },
            success_count: int_or(tag, SUCCESS_COUNT, 0),
            custom_name: custom_name(tag, CUSTOM_NAME),
            track_output,
            last_output: if track_output {
                custom_name(tag, LAST_OUTPUT)
                    .as_deref()
                    .map(component::encode)
            } else {
                None
            },
            update_last_execution,
            last_execution,
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        tag.insert(COMMAND.to_owned(), Tag::String(self.command.clone()));
        tag.insert(SUCCESS_COUNT.to_owned(), Tag::Int(self.success_count));
        if let Some(name) = &self.custom_name {
            tag.insert(CUSTOM_NAME.to_owned(), component::encode(name));
        }
        tag.insert(
            TRACK_OUTPUT.to_owned(),
            Tag::Byte(i8::from(self.track_output)),
        );
        if self.track_output
            && let Some(output) = &self.last_output
        {
            tag.insert(LAST_OUTPUT.to_owned(), output.clone());
        }
        tag.insert(
            UPDATE_LAST_EXECUTION.to_owned(),
            Tag::Byte(i8::from(self.update_last_execution)),
        );
        if self.update_last_execution && self.last_execution != NEVER {
            tag.insert(LAST_EXECUTION.to_owned(), Tag::Long(self.last_execution));
        }
    }

    pub fn last_output_or_empty(&self) -> Tag {
        self.last_output
            .clone()
            .unwrap_or_else(|| Tag::String(String::new()))
    }

    pub fn start_perform(&mut self, game_time: i64, enabled: bool) -> Perform {
        if self.last_execution == game_time {
            return Perform::Finished(false);
        }
        if self.command.eq_ignore_ascii_case(SEARGE) {
            self.last_output = Some(Tag::String(SEARGE_OUTPUT.to_owned()));
            self.success_count = 1;
            return Perform::Finished(true);
        }
        self.success_count = 0;
        if enabled && !self.command.is_empty() {
            self.last_output = None;
            return Perform::Run;
        }
        self.mark_executed(game_time);
        Perform::Finished(true)
    }

    pub fn finish_perform(&mut self, successes: i32, output: Option<Tag>, game_time: i64) -> bool {
        self.success_count = self.success_count.wrapping_add(successes);
        let updated = output.is_some();
        if updated {
            self.last_output = output;
        }
        self.mark_executed(game_time);
        updated
    }

    fn mark_executed(&mut self, game_time: i64) {
        self.last_execution = if self.update_last_execution {
            game_time
        } else {
            NEVER
        };
    }
}
