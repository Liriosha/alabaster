use std::cell::{Cell, RefCell};
use std::rc::Rc;

use calcite_nbt::Tag;

use super::super::super::Game;
use super::super::super::text::Text;
use super::super::execute::Store;
use super::super::source::{Source, Sources};
use super::Escape;

#[derive(Debug, Default)]
pub struct Accumulator {
    any: Cell<bool>,
    sum: Cell<i32>,
}

impl Accumulator {
    fn add(&self, result: i32) {
        self.any.set(true);
        self.sum.set(self.sum.get().wrapping_add(result));
    }

    pub fn total(&self) -> Option<i32> {
        self.any.get().then(|| self.sum.get())
    }
}

#[derive(Debug, Clone)]
pub enum Sink {
    Store(Store),
    FunctionResult {
        source: Source,
        function: Rc<str>,
    },
    Accumulate(Rc<Accumulator>),
    CountSuccesses(Rc<Cell<i32>>),
    Filter {
        passes_nonzero: bool,
        source: Source,
        passed: Rc<RefCell<Sources>>,
    },
}

#[derive(Debug, Clone, Default)]
pub struct Callback(Rc<[Sink]>);

impl Callback {
    pub fn empty() -> Callback {
        Callback::default()
    }

    pub fn of(sink: Sink) -> Callback {
        Callback(Rc::from([sink]))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn chain(&self, second: &Callback) -> Callback {
        if self.is_empty() {
            return second.clone();
        }
        if second.is_empty() {
            return self.clone();
        }
        Callback(self.0.iter().chain(second.0.iter()).cloned().collect())
    }

    pub fn then(&self, sink: Sink) -> Callback {
        self.chain(&Callback::of(sink))
    }
}

impl Game {
    pub(in crate::game) fn report_result(
        &mut self,
        callback: &Callback,
        success: bool,
        result: i32,
    ) -> Result<(), Escape> {
        for sink in callback.0.iter() {
            match sink {
                Sink::Store(store) => self.store_result(store, success, result)?,
                Sink::FunctionResult { source, function } => {
                    let message = || {
                        let arguments = vec![Tag::String(function.to_string()), Tag::Int(result)];
                        Text::translatable("commands.function.result", arguments).into_tag()
                    };
                    self.send_success(source, message, true);
                }
                Sink::Accumulate(accumulator) => accumulator.add(result),
                Sink::CountSuccesses(count) => {
                    if success {
                        count.set(count.get().wrapping_add(1));
                    }
                }
                Sink::Filter {
                    passes_nonzero,
                    source,
                    passed,
                } => {
                    if (result != 0) == *passes_nonzero {
                        passed.borrow_mut().push(Rc::clone(source));
                    }
                }
            }
        }
        Ok(())
    }
}
