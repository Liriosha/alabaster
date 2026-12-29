mod callback;
mod tasks;
mod trace;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use calcite_data::game_rule_ids::{MAX_COMMAND_FORKS, MAX_COMMAND_SEQUENCE_LENGTH};
use calcite_nbt::Tag;

use super::super::Game;
use super::super::functions::{Instantiated, Thrown};
use super::Chain;
use super::message::{CommandError, runtime_exception};
use super::source::{Source, Sources};
use crate::log;

pub use callback::{Accumulator, Callback, Sink};
pub use trace::Tracer;

pub type Reentrant = Vec<Box<dyn FnOnce(&mut Execution)>>;

const MAX_QUEUE_DEPTH: usize = 10_000_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChainModifiers {
    pub forked: bool,
    pub returns: bool,
}

#[derive(Debug, Clone, Copy)]
enum FrameControl {
    ClearQueue,
    DiscardFrom(u32),
}

pub struct Frame {
    pub depth: u32,
    pub result: Callback,
    control: FrameControl,
}

pub struct Step {
    pub chain: Rc<Chain>,
    pub stage: usize,
    pub modifiers: ChainModifiers,
    pub original: Source,
    pub sources: Sources,
}

impl Step {
    pub fn next(self, modifiers: ChainModifiers, sources: Sources) -> Step {
        Step {
            stage: self.stage + 1,
            modifiers,
            sources,
            ..self
        }
    }
}

pub enum Action {
    Build(Step),
    Filtered(Step, Rc<RefCell<Sources>>),
    Execute {
        modifiers: ChainModifiers,
        chain: Rc<Chain>,
        source: Source,
    },
    Executes {
        modifiers: ChainModifiers,
        chain: Rc<Chain>,
        sources: Rc<[Source]>,
        next: usize,
    },
    Call {
        function: Rc<Instantiated>,
        callback: Callback,
        returns_parent: bool,
        source: Source,
    },
    Lines {
        function: Rc<Instantiated>,
        next: usize,
        source: Source,
    },
    Fallthrough,
    Isolated {
        functions: Rc<[Rc<Instantiated>]>,
        source: Source,
        output: Callback,
    },
    Accumulated {
        accumulator: Rc<Accumulator>,
        callback: Callback,
    },
    TraceLine(Rc<str>),
    Feedback {
        source: Source,
        message: Tag,
    },
}

struct Entry {
    frame: Rc<Frame>,
    action: Action,
}

pub struct Escape(pub CommandError);

impl From<CommandError> for Escape {
    fn from(error: CommandError) -> Escape {
        Escape(error)
    }
}

impl From<&Thrown> for Escape {
    fn from(thrown: &Thrown) -> Escape {
        Escape(runtime_exception(thrown.class, thrown.message.clone()))
    }
}

pub fn escalate(error: CommandError) -> Result<CommandError, Escape> {
    if error.message.exception.is_some() {
        return Err(Escape(error));
    }
    Ok(error)
}

pub enum Failure {
    Syntax(CommandError),
    Escape(Escape),
}

impl From<CommandError> for Failure {
    fn from(error: CommandError) -> Failure {
        Failure::Syntax(error)
    }
}

impl From<Escape> for Failure {
    fn from(escape: Escape) -> Failure {
        Failure::Escape(escape)
    }
}

pub struct Execution {
    queue: VecDeque<Entry>,
    fresh: Vec<Entry>,
    limit: i32,
    quota: i32,
    fork_limit: i32,
    depth: u32,
    overflow: bool,
    traced: bool,
    discards: u64,
}

impl Execution {
    fn new(limit: i32, fork_limit: i32) -> Execution {
        Execution {
            queue: VecDeque::new(),
            fresh: Vec::new(),
            limit,
            quota: limit,
            fork_limit,
            depth: 0,
            overflow: false,
            traced: false,
            discards: 0,
        }
    }

    fn top_frame(&self, result: Callback) -> Rc<Frame> {
        if self.depth == 0 {
            return Rc::new(Frame {
                depth: 0,
                result,
                control: FrameControl::ClearQueue,
            });
        }
        let depth = self.depth + 1;
        Rc::new(Frame {
            depth,
            result,
            control: FrameControl::DiscardFrom(depth),
        })
    }

    pub fn queue_command(&mut self, chain: Rc<Chain>, source: Source, result: Callback) {
        let frame = self.top_frame(result);
        let step = Step {
            chain,
            stage: 0,
            modifiers: ChainModifiers::default(),
            original: Rc::clone(&source),
            sources: smallvec::smallvec![source],
        };
        self.queue(&frame, Action::Build(step));
    }

    pub fn queue_function(&mut self, function: Rc<Instantiated>, source: Source, result: Callback) {
        let frame = self.top_frame(result);
        let callback = source.callback.clone();
        let call = Action::Call {
            function,
            callback,
            returns_parent: false,
            source,
        };
        self.queue(&frame, call);
    }

    fn queue(&mut self, frame: &Rc<Frame>, action: Action) {
        if self.fresh.len() + self.queue.len() > MAX_QUEUE_DEPTH {
            self.overflow = true;
            self.fresh.clear();
            self.queue.clear();
        }
        if !self.overflow {
            self.fresh.push(Entry {
                frame: Rc::clone(frame),
                action,
            });
        }
    }

    fn push_fresh(&mut self) {
        for entry in self.fresh.drain(..).rev() {
            self.queue.push_front(entry);
        }
    }

    fn discard(&mut self, control: FrameControl) {
        self.discards += 1;
        match control {
            FrameControl::ClearQueue => self.queue.clear(),
            FrameControl::DiscardFrom(depth) => {
                while self
                    .queue
                    .front()
                    .is_some_and(|entry| entry.frame.depth >= depth)
                {
                    self.queue.pop_front();
                }
            }
        }
    }

    fn increment_cost(&mut self) {
        self.quota -= 1;
    }
}

pub struct Control<'a> {
    execution: &'a mut Execution,
    frame: &'a Rc<Frame>,
}

impl Control<'_> {
    pub fn queue(&mut self, action: Action) {
        self.execution.queue(self.frame, action);
    }

    pub fn frame(&self) -> &Rc<Frame> {
        self.frame
    }

    pub fn trace_here(&mut self) {
        self.execution.traced = true;
    }

    pub fn discard_frame(&mut self) {
        self.execution.discard(self.frame.control);
    }
}

impl Game {
    pub(in crate::game) fn execute_in_context(
        &mut self,
        seed: impl FnOnce(&mut Execution) + 'static,
    ) -> Result<(), Escape> {
        if self.shared.executing {
            self.reentrant.push(Box::new(seed));
            return Ok(());
        }
        let rules = &self.shared.world.rules;
        let limit = rules.int(MAX_COMMAND_SEQUENCE_LENGTH).max(1);
        let mut execution = Execution::new(limit, rules.int(MAX_COMMAND_FORKS));
        seed(&mut execution);
        self.shared.executing = true;
        let result = self.run_queue(&mut execution);
        self.shared.executing = false;
        self.reentrant.clear();
        result
    }

    pub(in crate::game) fn queue_in_context(
        &mut self,
        function: Rc<Instantiated>,
        source: Source,
    ) -> bool {
        if !self.shared.executing {
            return false;
        }
        self.reentrant
            .push(Box::new(move |execution: &mut Execution| {
                execution.queue_function(function, source, Callback::empty())
            }));
        true
    }

    fn run_queue(&mut self, execution: &mut Execution) -> Result<(), Escape> {
        let result = self.drain_queue(execution);
        if execution.traced {
            self.close_trace();
        }
        result
    }

    fn drain_queue(&mut self, execution: &mut Execution) -> Result<(), Escape> {
        execution.push_fresh();
        loop {
            if execution.quota <= 0 {
                log::info(&format!(
                    "Command execution stopped due to limit (executed {} commands)",
                    execution.limit
                ));
                break;
            }
            let Some(entry) = execution.queue.pop_front() else {
                break;
            };
            execution.depth = entry.frame.depth;
            self.run_entry(execution, entry)?;
            self.seed_reentrant(execution);
            if execution.overflow {
                log::error(&format!(
                    "Command execution stopped due to command queue overflow (max {MAX_QUEUE_DEPTH})"
                ));
                break;
            }
            execution.push_fresh();
        }
        execution.depth = 0;
        Ok(())
    }

    fn seed_reentrant(&mut self, execution: &mut Execution) {
        if self.reentrant.is_empty() {
            return;
        }
        for seed in std::mem::take(&mut self.reentrant) {
            seed(execution);
        }
    }

    fn run_entry(&mut self, execution: &mut Execution, entry: Entry) -> Result<(), Escape> {
        let Entry { frame, action } = entry;
        match action {
            Action::Build(step) => {
                if step.stage == 0 {
                    self.trace(|tracer| {
                        tracer.on_command(frame.depth, &step.chain.executable.input)
                    });
                }
                self.build_contexts(execution, &frame, step)
            }
            Action::Filtered(step, passed) => {
                let sources = std::mem::take(&mut *passed.borrow_mut());
                self.build_contexts(execution, &frame, Step { sources, ..step })
            }
            Action::Execute {
                modifiers,
                chain,
                source,
            } => self.execute_command(execution, frame.depth, modifiers, &chain, &source),
            Action::Executes {
                modifiers,
                chain,
                sources,
                next,
            } => {
                let task = tasks::execute_action(modifiers, &chain, &sources[next]);
                let count = sources.len();
                resume(execution, &frame, task, next, count, |next| {
                    Action::Executes {
                        modifiers,
                        chain,
                        sources,
                        next,
                    }
                });
                Ok(())
            }
            Action::Call {
                function,
                callback,
                returns_parent,
                source,
            } => {
                self.trace(|tracer| {
                    tracer.on_call(frame.depth, &function.id, function.lines.len())
                });
                call_function(
                    execution,
                    &frame,
                    &function,
                    callback,
                    returns_parent,
                    &source,
                );
                Ok(())
            }
            Action::Lines {
                function,
                mut next,
                source,
            } => {
                let count = function.lines.len();
                loop {
                    if execution.quota <= 0
                        || execution.overflow
                        || !execution.fresh.is_empty()
                        || !self.reentrant.is_empty()
                    {
                        let task = line_step(&function.lines[next], &source);
                        resume(execution, &frame, task, next, count, |next| Action::Lines {
                            function,
                            next,
                            source,
                        });
                        return Ok(());
                    }
                    let discards = execution.discards;
                    let step = line_build(&function.lines[next], &source);
                    self.trace(|tracer| {
                        tracer.on_command(frame.depth, &step.chain.executable.input)
                    });
                    self.build_contexts(execution, &frame, step)?;
                    self.seed_reentrant(execution);
                    next += 1;
                    if execution.discards != discards || next >= count {
                        return Ok(());
                    }
                    if execution.quota <= 0 || execution.overflow || !execution.fresh.is_empty() {
                        execution.queue(
                            &frame,
                            Action::Lines {
                                function,
                                next,
                                source,
                            },
                        );
                        return Ok(());
                    }
                }
            }
            Action::Fallthrough => {
                self.report_result(&frame.result, false, 0)?;
                execution.discard(frame.control);
                Ok(())
            }
            Action::Isolated {
                functions,
                source,
                output,
            } => {
                let depth = frame.depth + 1;
                let isolated = Rc::new(Frame {
                    depth,
                    result: output,
                    control: FrameControl::DiscardFrom(depth),
                });
                for function in functions.iter() {
                    let call = Action::Call {
                        function: Rc::clone(function),
                        callback: isolated.result.clone(),
                        returns_parent: true,
                        source: Rc::clone(&source),
                    };
                    execution.queue(&isolated, call);
                }
                execution.queue(&isolated, Action::Fallthrough);
                Ok(())
            }
            Action::Accumulated {
                accumulator,
                callback,
            } => {
                if let Some(total) = accumulator.total() {
                    self.report_result(&callback, true, total)?;
                }
                Ok(())
            }
            Action::TraceLine(line) => {
                self.trace(|tracer| tracer.line(&line));
                Ok(())
            }
            Action::Feedback { source, message } => {
                self.send_success(&source, || message, true);
                Ok(())
            }
        }
    }
}

fn call_function(
    execution: &mut Execution,
    frame: &Rc<Frame>,
    function: &Rc<Instantiated>,
    callback: Callback,
    returns_parent: bool,
    source: &Source,
) {
    execution.increment_cost();
    let depth = frame.depth + 1;
    let control = if returns_parent {
        frame.control
    } else {
        FrameControl::DiscardFrom(depth)
    };
    let called = Rc::new(Frame {
        depth,
        result: callback,
        control,
    });
    schedule(
        execution,
        &called,
        function.lines.len(),
        |index| line_step(&function.lines[index], source),
        |next| Action::Lines {
            function: Rc::clone(function),
            next,
            source: Rc::clone(source),
        },
    );
}

fn line_step(chain: &Rc<Chain>, source: &Source) -> Action {
    Action::Build(line_build(chain, source))
}

fn line_build(chain: &Rc<Chain>, source: &Source) -> Step {
    Step {
        chain: Rc::clone(chain),
        stage: 0,
        modifiers: ChainModifiers::default(),
        original: Rc::clone(source),
        sources: smallvec::smallvec![Rc::clone(source)],
    }
}

fn schedule(
    execution: &mut Execution,
    frame: &Rc<Frame>,
    count: usize,
    task: impl Fn(usize) -> Action,
    continuation: impl FnOnce(usize) -> Action,
) {
    match count {
        0 => {}
        1 | 2 => {
            for index in 0..count {
                execution.queue(frame, task(index));
            }
        }
        _ => execution.queue(frame, continuation(0)),
    }
}

fn resume(
    execution: &mut Execution,
    frame: &Rc<Frame>,
    task: Action,
    next: usize,
    count: usize,
    continuation: impl FnOnce(usize) -> Action,
) {
    execution.queue(frame, task);
    if next + 1 < count {
        execution.queue(frame, continuation(next + 1));
    }
}
