use std::time::Duration;

use knave_expand::diagnostic::DiagnosticCode;

use crate::knave_process::KnaveProcess;
use crate::panic_report::PanicReport;
use crate::timed_command::{Completion, Finished};
use crate::verdict::{RunOutcome, Verdict};

pub struct InterpretRun<'a> {
    process: KnaveProcess<'a>,
}

impl<'a> InterpretRun<'a> {
    const INTERPRET: &'static str = "interpret";
    const CHECK: &'static str = "check";

    pub fn new(process: KnaveProcess<'a>) -> Self {
        Self { process }
    }

    pub fn verdict(&self, limit: Duration) -> Verdict {
        match self.process.completion(&[Self::INTERPRET], limit) {
            Ok(Completion::Finished(finished)) => self.interpreted(finished, limit),
            Ok(Completion::TimedOut) => Verdict::Ran(RunOutcome::timed_out()),
            Err(error) => Verdict::Unsupported(format!("cannot run knave: {error}")),
        }
    }

    fn interpreted(&self, finished: Finished, limit: Duration) -> Verdict {
        let rejections = self.process.rejections(&finished);
        if rejections.is_empty() {
            return self.without_warnings(finished, limit);
        }
        let uninterpreted = (rejections.iter())
            .find(|rejection| rejection.code == Some(DiagnosticCode::UNINTERPRETED_FORM));
        match uninterpreted {
            Some(refusal) => Verdict::Unsupported(refusal.to_string()),
            None => self.process.refused(&finished, limit),
        }
    }

    fn without_warnings(&self, mut interpreted: Finished, limit: Duration) -> Verdict {
        if interpreted.stderr.is_empty() {
            return Verdict::Ran(PanicReport::outcome(interpreted));
        }
        match self.process.succeeded(&[Self::CHECK], limit) {
            Ok(checked) => {
                if let Some(written) = interpreted.stderr.strip_prefix(&checked.stderr[..]) {
                    interpreted.stderr = written.to_vec();
                }
                Verdict::Ran(PanicReport::outcome(interpreted))
            }
            Err(refused) => refused,
        }
    }
}
