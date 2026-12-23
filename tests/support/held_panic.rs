use std::cell::RefCell;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

pub struct HeldPanic {
    report: String,
}

impl HeldPanic {
    thread_local! {
        static HELD_REPORT: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    pub fn catch<Outcome>(work: impl FnOnce() -> Outcome) -> Result<Outcome, Self> {
        Self::hold_reports_of_catching_threads();
        Self::HELD_REPORT.set(Some(String::new()));
        let outcome = panic::catch_unwind(AssertUnwindSafe(work));
        let report = Self::HELD_REPORT.take().unwrap_or_default();
        outcome.map_err(|_| Self { report })
    }

    pub fn raise(self) -> ! {
        panic!("{}", self.report)
    }

    fn hold_reports_of_catching_threads() {
        static HOOK: Once = Once::new();
        HOOK.call_once(|| {
            let print = panic::take_hook();
            panic::set_hook(Box::new(move |panic| {
                Self::HELD_REPORT.with_borrow_mut(|held| match held {
                    Some(report) => *report = panic.to_string(),
                    None => print(panic),
                });
            }));
        });
    }
}
