use crate::cli::exit_status::ExitStatus;
use crate::diagnostic::Diagnostics;

pub enum ProgramRefusal {
    Reported(ExitStatus),
    Unreported(Diagnostics),
}

impl ProgramRefusal {
    pub fn reported_by(self, report: impl FnOnce(Diagnostics) -> ExitStatus) -> ExitStatus {
        match self {
            Self::Reported(status) => status,
            Self::Unreported(refusal) => report(refusal),
        }
    }
}

impl From<ExitStatus> for ProgramRefusal {
    fn from(status: ExitStatus) -> Self {
        Self::Reported(status)
    }
}

impl From<Diagnostics> for ProgramRefusal {
    fn from(refusal: Diagnostics) -> Self {
        Self::Unreported(refusal)
    }
}
