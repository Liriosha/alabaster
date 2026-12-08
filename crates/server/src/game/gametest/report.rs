use calcite_nbt::Tag;

use super::super::Game;
use super::super::commands::Source;
use super::info::{InfoId, TestError};
use super::places::{output_player_coordinates, output_test_coordinates};
use super::runner::Batch;
use super::structure::FINISHED;
use crate::game::text::Text;

const GREEN: &str = "green";
const RED: &str = "red";
const YELLOW: &str = "yellow";

impl Game {
    fn say(&self, color: &str, text: &str) {
        self.send_system_message(&Text::literal(text).color(color).into_tag());
    }

    fn report_counts(&self, id: InfoId) -> (i32, i32) {
        let report = self.game_tests.infos[id].report;
        self.game_tests
            .runner
            .as_ref()
            .map_or((0, 0), |runner| runner.reports[report])
    }

    pub(in crate::game) fn announce_batch(&self, source: &Source, batch: &Batch) {
        let args = vec![
            Tag::String(batch.environment.registered_name().to_owned()),
            Tag::Int(batch.index as i32),
        ];
        self.send_success(
            source,
            || Text::translatable("commands.test.batch.starting", args).into_tag(),
            true,
        );
    }

    pub(in crate::game) fn test_passed(&mut self, id: InfoId) {
        self.report_test_passed(id);
        self.show_summary_if_done(id);
        self.batch_test_done(id, true);
    }

    pub(in crate::game) fn test_failed(&mut self, id: InfoId) {
        self.report_test_failed(id);
        self.show_summary_if_done(id);
        let test = self.game_tests.infos[id].test.id.clone();
        self.game_tests.remember_failed(&test);
        self.batch_test_done(id, false);
    }

    fn report_test_passed(&mut self, id: InfoId) {
        let report = self.game_tests.infos[id].report;
        if let Some(runner) = self.runner() {
            runner.reports[report].1 += 1;
        }
        let (attempts, successes) = self.report_counts(id);
        let info = &self.game_tests.infos[id];
        if info.retry.has_retries() {
            self.handle_retry(id, true);
        } else if !info.is_flaky() {
            let text = format!(
                "{} passed! ({}ms / {}gameticks)",
                info.id(),
                info.run_time(),
                info.tick
            );
            self.report_passed(id, &text);
        } else if successes >= info.test.required_successes {
            let text = format!(
                "{} passed {successes} times of {attempts} attempts.",
                info.id()
            );
            self.report_passed(id, &text);
        } else {
            self.say(
                GREEN,
                &format!(
                    "Flaky test {} succeeded, attempt: {attempts} successes: {successes}",
                    info.id()
                ),
            );
            self.rerun_test(id);
        }
    }

    fn report_test_failed(&mut self, id: InfoId) {
        let (attempts, successes) = self.report_counts(id);
        let info = &self.game_tests.infos[id];
        if !info.is_flaky() {
            self.report_failure(id, None);
            if self.game_tests.infos[id].retry.has_retries() {
                self.handle_retry(id, false);
            }
            return;
        }
        let test = &info.test;
        let mut text = format!(
            "Flaky test {} failed, attempt: {attempts}/{}",
            info.id(),
            test.max_attempts
        );
        if test.required_successes > 1 {
            text.push_str(&format!(
                ", successes: {successes} ({} required)",
                test.required_successes
            ));
        }
        self.say(YELLOW, &text);
        if test.max_attempts - attempts + successes >= test.required_successes {
            self.rerun_test(id);
        } else {
            self.report_failure(id, Some((attempts, successes)));
        }
    }

    fn handle_retry(&mut self, id: InfoId, passed: bool) {
        let (attempts, successes) = self.report_counts(id);
        let info = &self.game_tests.infos[id];
        let retry = info.retry;
        let mut report = format!(
            "[Run: {attempts:4}, Ok: {successes:4}, Fail: {:4}",
            attempts - successes
        );
        if !retry.unlimited() {
            report.push_str(&format!(", Left: {:4}", retry.tries - attempts));
        }
        report.push(']');
        let outcome = if passed { "passed" } else { "failed" };
        let text = format!("{report:<53}{} {outcome}! {}ms", info.id(), info.run_time());
        if passed {
            self.report_passed(id, &text);
        } else {
            self.say(RED, &text);
        }
        if retry.has_tries_left(attempts, successes) {
            self.rerun_test(id);
        }
    }

    fn report_passed(&mut self, id: InfoId, text: &str) {
        let info = &self.game_tests.infos[id];
        if let Some(block) = info.block {
            self.set_test_status(info.level, block, FINISHED);
        }
        self.say(GREEN, text);
        self.report_global_success(id);
    }

    fn report_failure(&mut self, id: InfoId, exhausted: Option<(i32, i32)>) {
        let info = &self.game_tests.infos[id];
        let Some(error) = info.error.clone() else {
            return;
        };
        let description = match exhausted {
            None if error.is_assert() => error.description(),
            _ => Tag::String(error.message()),
        };
        let (level, block, required) = (info.level, info.block, info.test.required);
        if let Some(pos) = block {
            self.set_test_error(level, pos, description);
        }
        let info = &self.game_tests.infos[id];
        let message = match exhausted {
            None => error.message(),
            Some((attempts, successes)) => format!(
                "Not enough successes: {successes} out of {attempts} attempts. Required successes: {}. max attempts: {}. cause: {}",
                info.test.required_successes,
                info.test.max_attempts,
                error.message()
            ),
        };
        let optional = if required { "" } else { "(optional) " };
        self.say(
            if required { RED } else { YELLOW },
            &format!("{optional}{} failed! {message}", info.id()),
        );
        if let TestError::AssertPos {
            message, absolute, ..
        } = &error
        {
            self.mark_test_error(id, *absolute, message.clone());
        }
        self.report_global_failure(id);
    }

    fn show_summary_if_done(&mut self, id: InfoId) {
        let dimension = self
            .shared
            .world
            .level_index(&self.game_tests.infos[id].test.dimension);
        let Some(summary) = self
            .game_tests
            .runner
            .as_mut()
            .and_then(|runner| runner.summary.as_mut())
        else {
            return;
        };
        if let Some(dimension) =
            dimension.filter(|dimension| !summary.dimensions.contains(dimension))
        {
            summary.dimensions.push(dimension);
        }
        let infos = &self.game_tests.infos;
        if !summary.tests.iter().all(|&test| infos[test].done) {
            return;
        }
        let failed = |required: bool| {
            summary
                .tests
                .iter()
                .filter(|&&test| {
                    infos[test].error.is_some() && infos[test].test.required == required
                })
                .count() as i32
        };
        let (total, failed_required, failed_optional) =
            (summary.tests.len() as i32, failed(true), failed(false));
        let (source, dimensions) = (summary.source.clone(), summary.dimensions.clone());
        self.send_success(
            &source,
            || {
                Text::translatable("commands.test.summary", vec![Tag::Int(total)])
                    .color("white")
                    .into_tag()
            },
            true,
        );
        if failed_required > 0 {
            self.send_failure(
                &source,
                Text::translatable(
                    "commands.test.summary.failed",
                    vec![Tag::Int(failed_required)],
                )
                .into_tag(),
            );
        } else {
            self.send_success(
                &source,
                || {
                    Text::translatable("commands.test.summary.all_required_passed", Vec::new())
                        .color(GREEN)
                        .into_tag()
                },
                true,
            );
        }
        if failed_optional > 0 {
            self.send_source_message(
                &source,
                &Text::translatable(
                    "commands.test.summary.optional_failed",
                    vec![Tag::Int(failed_optional)],
                )
                .into_tag(),
            );
        }
        output_player_coordinates(self, &source, &dimensions);
        output_test_coordinates(self, &source, &dimensions);
    }

    fn batch_test_done(&mut self, id: InfoId, passed: bool) {
        let info = &self.game_tests.infos[id];
        let (Some(tracker), level) = (info.batch, info.level) else {
            return;
        };
        if passed {
            if let Some(test) = self.info_test_box(id) {
                self.remove_barriers(level, &test);
            }
        } else if self.runner().is_some_and(|runner| runner.halt_on_error) {
            self.end_current_environment();
            self.unforce_all_chunks(level);
            self.clear_game_tests();
            return;
        }
        let Some(runner) = self.game_tests.runner.as_ref() else {
            return;
        };
        let tracked = &runner.trackers[tracker];
        if tracked
            .tests
            .iter()
            .all(|&test| self.game_tests.infos[test].done)
        {
            let next = tracked.index + 1;
            self.unforce_all_chunks(level);
            self.run_batch(next);
        }
    }
}
