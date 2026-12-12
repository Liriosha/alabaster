use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

thread_local! {
    static CATCHING: Cell<u32> = const { Cell::new(0) };
}

pub struct JavaException {
    pub class: &'static str,
    pub message: String,
}

impl JavaException {
    #[track_caller]
    pub fn throw(class: &'static str, message: &str) -> ! {
        if CATCHING.get() == 0 {
            panic!("{message}");
        }
        resume_unwind(Box::new(JavaException {
            class,
            message: message.to_owned(),
        }))
    }

    pub fn catching<T>(run: impl FnOnce() -> T) -> Result<T, JavaException> {
        CATCHING.set(CATCHING.get() + 1);
        let outcome = catch_unwind(AssertUnwindSafe(run));
        CATCHING.set(CATCHING.get() - 1);
        outcome.map_err(|panic| match panic.downcast::<JavaException>() {
            Ok(thrown) => *thrown,
            Err(other) => resume_unwind(other),
        })
    }
}
