use std::any::Any;

pub struct ReportedException {
    pub title: &'static str,
    pub exception: String,
}

impl ReportedException {
    pub fn throw(title: &'static str, exception: String) -> ! {
        std::panic::resume_unwind(Box::new(ReportedException { title, exception }))
    }

    pub fn of(panic: &(dyn Any + Send)) -> Option<&ReportedException> {
        panic.downcast_ref::<ReportedException>()
    }

    pub fn null_invoke(method: &str, variable: &str) -> String {
        format!(
            "java.lang.NullPointerException: Cannot invoke \"{method}\" because \"{variable}\" is null"
        )
    }
}
